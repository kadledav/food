// Runs the browser suites, many at once: node tests/web/run.mjs --help

import { execFileSync, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { parseArgs } from 'node:util';

import { neededBy, SUITES } from './suites.mjs';

const HELP = `Usage: node tests/web/run.mjs [options]

  --browser webkit|chromium   only in this browser (default: both)
  --only NAME                 only suites with NAME in their name; may be repeated
  --test TEXT                 only tests with TEXT in their title
  --changed REF               only suites that the changes since REF need
  --jobs N                    so many at once (default: 3)
  --shard I/N                 only the I-th of N parts that take equally long
  --hour H                    the hour of the day in the app (default: early afternoon)
  --verbose                   show also what passed
  --list                      only say what would be run

The app is taken from target/debug/food or FOOD_BIN; build it before.`;

const BROWSERS = ['webkit', 'chromium'];
/** Longer than any suite takes on a busy machine. */
const LIMIT_MS = 5 * 60_000;
const HERE = import.meta.dirname;
const ROOT = path.join(HERE, '../..');
const OUTPUT = process.env.FOOD_WEB_OUTPUT ?? path.join(HERE, 'output');

const fail = (message) => {
  console.error(message);
  process.exit(2);
};

const options = readOptions();
checkTable();
const jobs = chooseJobs();
if (options.list) {
  for (const { name, browser, seconds } of jobs) console.log(`${name} in ${browser}, about ${seconds} s`);
  process.exit();
}
await run();

function readOptions() {
  let values;
  try {
    ({ values } = parseArgs({
      options: {
        browser: { type: 'string', multiple: true, default: BROWSERS },
        only: { type: 'string', multiple: true, default: [] },
        test: { type: 'string' },
        changed: { type: 'string' },
        jobs: { type: 'string', default: '3' },
        shard: { type: 'string', default: '1/1' },
        hour: { type: 'string' },
        verbose: { type: 'boolean', default: false },
        list: { type: 'boolean', default: false },
        help: { type: 'boolean', default: false },
      },
    }));
  } catch (error) {
    fail(`${error.message}\n\n${HELP}`);
  }
  if (values.help) {
    console.log(HELP);
    process.exit();
  }
  for (const browser of values.browser) if (!BROWSERS.includes(browser)) fail(`Unknown browser ${browser}: ${BROWSERS.join(' or ')}`);
  const [index, count] = values.shard.split('/').map(Number);
  if (!(Number.isInteger(index) && Number.isInteger(count) && index >= 1 && index <= count)) fail(`--shard ${values.shard}: I/N, for example 2/3`);
  const jobs = Number(values.jobs);
  if (!(Number.isInteger(jobs) && jobs >= 1)) fail(`--jobs ${values.jobs}: a whole number from 1`);
  return { ...values, jobs, shard: { index, count } };
}

/** A suite that the table forgot would never run. */
function checkTable() {
  const files = fs.readdirSync(path.join(HERE, 'suites')).filter((file) => file.endsWith('.mjs')).map((file) => file.slice(0, -4));
  const forgotten = files.filter((name) => !(name in SUITES));
  const gone = Object.keys(SUITES).filter((name) => !files.includes(name));
  if (forgotten.length) fail(`Not in tests/web/suites.mjs: ${forgotten.join(', ')}`);
  if (gone.length) fail(`In tests/web/suites.mjs, but without a file: ${gone.join(', ')}`);
}

function chooseJobs() {
  let names = Object.keys(SUITES);
  if (options.changed) {
    const git = (...args) => execFileSync('git', args, { cwd: ROOT, encoding: 'utf8' }).split('\n').filter(Boolean);
    let files;
    try {
      const base = git('merge-base', options.changed, 'HEAD')[0];
      files = [...new Set([...git('diff', '--name-only', '--no-renames', base), ...git('ls-files', '--others', '--exclude-standard')])];
    } catch {
      fail(`--changed ${options.changed}: git does not know it`);
    }
    const { names: needed, because } = neededBy(files);
    names = needed;
    console.log(`${files.length} changed files need ${because ? `everything (${because})` : `${names.length} of ${Object.keys(SUITES).length} suites`}`);
  }
  if (options.only.length) {
    names = names.filter((name) => options.only.some((part) => name.includes(part)));
    if (!names.length) fail(`No suite is called like ${options.only.join(' or ')}: ${Object.keys(SUITES).join(', ')}`);
  }
  const jobs = names.flatMap((name) => (SUITES[name].browsers ?? BROWSERS)
    .filter((browser) => options.browser.includes(browser))
    .map((browser) => ({ name, browser, seconds: SUITES[name].seconds })))
    .sort((a, b) => b.seconds - a.seconds);
  // The longest first, each to the part that has the least so far.
  const parts = Array.from({ length: options.shard.count }, () => ({ seconds: 0, jobs: [] }));
  for (const job of jobs) {
    const part = parts.reduce((least, each) => (each.seconds < least.seconds ? each : least));
    part.seconds += job.seconds;
    part.jobs.push(job);
  }
  return parts[options.shard.index - 1].jobs;
}

async function run() {
  if (!process.env.FOOD_BIN && !fs.existsSync(path.join(ROOT, 'target/debug/food'))) fail('Build the app first: cargo build');
  fs.rmSync(OUTPUT, { recursive: true, force: true });
  const from = Date.now();
  const running = new Set();
  for (const signal of ['SIGINT', 'SIGTERM']) {
    process.once(signal, () => {
      for (const child of running) stop(child);
      process.exit(130);
    });
  }
  const waiting = [...jobs];
  const results = [];
  const worker = async () => {
    for (let job; (job = waiting.shift());) {
      const result = await runSuite(job, running);
      results.push(result);
      report(result, results.length);
    }
  };
  await Promise.all(Array.from({ length: Math.min(options.jobs, jobs.length) }, worker));

  const failed = results.filter(({ isOk }) => !isOk);
  const sum = (key) => results.reduce((total, result) => total + result[key], 0);
  console.log(`\n${results.length} suites, ${sum('passed')} tests passed, ${sum('failed')} failed, ${seconds(Date.now() - from)} s (one after another ${seconds(sum('ms'))} s)`);
  for (const { name, browser, log } of failed) console.log(`FAILED ${name} in ${browser}: ${path.relative(process.cwd(), log)}`);
  // A title that fits nothing must not look like a success.
  if (options.test && !sum('passed') && !failed.length) fail(`No test has "${options.test}" in its title`);
  process.exitCode = failed.length ? 1 : 0;
}

function runSuite({ name, browser }, running) {
  return new Promise((resolve) => {
    const from = Date.now();
    // A group of its own, so that its browser and servers can be stopped with it.
    const child = spawn(process.execPath, [path.join(HERE, 'suites', `${name}.mjs`)], {
      detached: true,
      stdio: ['ignore', 'pipe', 'pipe'],
      env: {
        ...process.env,
        FOOD_WEB_BROWSER: browser,
        FOOD_WEB_OUTPUT: OUTPUT,
        ...(options.test && { FOOD_WEB_TEST: options.test }),
        ...(options.hour && { FOOD_WEB_HOUR: options.hour }),
      },
    });
    running.add(child);
    let output = '';
    for (const stream of [child.stdout, child.stderr]) stream.setEncoding('utf8').on('data', (part) => { output += part; });
    const limit = setTimeout(() => {
      output += `FAIL  stopped after ${LIMIT_MS / 1000} s\n`;
      stop(child);
    }, LIMIT_MS);
    child.on('close', (code) => {
      clearTimeout(limit);
      running.delete(child);
      const count = (pattern) => (output.match(pattern) ?? []).length;
      const isOk = code === 0;
      const log = path.join(OUTPUT, `${name}-${browser}.log`);
      if (!isOk) {
        fs.mkdirSync(OUTPUT, { recursive: true });
        fs.writeFileSync(log, output);
      }
      resolve({ name, browser, isOk, output, log, ms: Date.now() - from, passed: count(/^ok /gm), failed: count(/^FAIL /gm) });
    });
  });
}

function stop(child) {
  try {
    process.kill(-child.pid, 'SIGKILL');
  } catch {
    // It has just ended by itself.
  }
}

function report({ name, browser, isOk, output, ms, passed }, count) {
  console.log(`${isOk ? 'ok    ' : 'FAILED'} ${String(count).padStart(3)}/${jobs.length}  ${name} in ${browser}, ${passed} tests, ${seconds(ms)} s`);
  if (!isOk || options.verbose) console.log(output.trimEnd().replace(/^/gm, '         '));
}

function seconds(ms) {
  return Math.round(ms / 1000);
}
