// The app and what it talks to: each suite has its own of all three, on ports
// that the system gives them, with a database in a folder of its own.

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { CLIENT_ID, CLIENT_SECRET } from './google.mjs';
import { moveBack } from './older-database.mjs';
import { until, zone } from './time.mjs';

const ROOT = path.resolve(import.meta.dirname, '../../..');
const APP = process.env.FOOD_BIN ?? path.join(ROOT, 'target/debug/food');

/** Starts a program and waits for the line that says its port. */
async function launch(command, args, says, env) {
  const child = spawn(command, args, { env, stdio: ['ignore', 'pipe', 'pipe'] });
  // A suite that breaks leaves nothing running.
  const kill = () => child.kill();
  process.on('exit', kill);
  child.on('exit', () => process.off('exit', kill));
  const program = { log: '' };
  let failure = null;
  for (const stream of [child.stdout, child.stderr]) stream.on('data', (data) => { program.log += data; });
  child.on('error', (error) => { failure = error; });
  child.on('exit', (code) => { failure ??= new Error(`${command} ended with ${code}: ${program.log}`); });
  await until(() => {
    // Nothing to wait for any more, so this one is not repeated.
    if (failure) return;
    program.port = Number(says.exec(program.log)?.[1]);
    if (!program.port) throw new Error(`${command} ${args.join(' ')} does not say its port: ${program.log}`);
  }, 30_000);
  if (failure) throw failure;
  program.stop = () => new Promise((resolve) => {
    if (child.exitCode !== null) return resolve();
    child.on('exit', resolve);
    child.kill();
    return undefined;
  });
  return program;
}

const fake = (name, delay) => launch(
  'python3',
  [path.join(ROOT, 'tools', name), '--port', '0', '--delay', String(delay)],
  /on http:\/\/127\.0\.0\.1:(\d+)/,
  { PATH: process.env.PATH },
);

/**
 * `productsAreOn` false: the app has Open Food Facts switched off. `google` is
 * what stands in for Google, see google.mjs; `login` "google" for no passwords.
 */
export async function startServers({ analysisDelay, dailyAnalyses = 500, productsAreOn, google = null, login = 'password' }) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'food-web-'));
  const [claude, products] = await Promise.all([fake('fake-claude.py', analysisDelay), fake('fake-products.py', 0.2)]);
  const database = path.join(folder, 'test.sqlite');
  const env = {
    PATH: process.env.PATH,
    NO_COLOR: '1',
    FOOD_DB: database,
    FOOD_LISTEN: '127.0.0.1:0',
    FOOD_TIMEZONE: zone,
    FOOD_DAILY_ANALYSES: String(dailyAnalyses),
    FOOD_ANTHROPIC_API_KEY: 'fake',
    FOOD_ANTHROPIC_BASE_URL: `http://127.0.0.1:${claude.port}`,
    FOOD_OPEN_FOOD_FACTS: productsAreOn ? 'on' : 'off',
    FOOD_OPEN_FOOD_FACTS_URL: `http://127.0.0.1:${products.port}`,
    ...(google && { FOOD_GOOGLE_CLIENT_ID: CLIENT_ID, FOOD_GOOGLE_CLIENT_SECRET: CLIENT_SECRET, FOOD_GOOGLE_URL: google.url, FOOD_LOGIN: login }),
  };
  const run = (more) => launch(APP, [], /listening on 127\.0\.0\.1:(\d+)/, { ...env, ...more });
  let app = await run({});
  return {
    port: app.port,
    setupCode: /administrator: (\w+)/.exec(app.log)[1],
    log: () => app.log,
    /** The app ends and starts again on the same port, with other settings. */
    restart: async (more) => {
      await app.stop();
      app = await run({ FOOD_LISTEN: `127.0.0.1:${app.port}`, ...more });
    },
    /** The app ends and starts again over what an older version has left: a database with this schema. */
    upgradeFrom: async (version) => {
      await app.stop();
      moveBack(database, version);
      app = await run({ FOOD_LISTEN: `127.0.0.1:${app.port}` });
    },
    stop: async () => {
      await Promise.all([app, claude, products].map((program) => program.stop()));
      fs.rmSync(folder, { recursive: true, force: true });
    },
  };
}
