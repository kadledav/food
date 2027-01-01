// Two versions of the app that really do not work together, for suites that
// change what the server has.

import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const WEB = path.join(import.meta.dirname, '../../../web');
const MARK = 'of the other version';

/** What the other version has different. Its main module does not run with the usual words. */
const CHANGES = {
  '/': (text) => text.replace('<html ', `<html data-page="${MARK}" `),
  '/js/words.js': (text) => `${text}\nexport const mark = '${MARK}';\n`,
  '/js/main.js': (text) => `import { mark } from './words.js';\n${text}\ndocument.documentElement.dataset.main = mark;\n`,
};

const changed = (address, text) => CHANGES[address]?.(text) ?? null;

/** For `network.rewrite`: the server has the other version, with a worker that knows its hashes. */
export function otherVersion(address, text) {
  if (address !== '/sw.js') return changed(address, text);
  let worker = text.replace(/VERSION = '...../, "VERSION = 'other");
  for (const one of Object.keys(CHANGES)) {
    const usual = fs.readFileSync(path.join(WEB, one === '/' ? 'index.html' : one), 'utf8');
    worker = worker.replace(hash(usual), hash(changed(one, usual)));
  }
  return worker;
}

/** For `network.rewrite`: something before the app changes what it sends, and the worker knows nothing of it. */
export const meddler = (address, text) => (address in CHANGES && address !== '/js/main.js' ? CHANGES[address](text) : null);

const hash = (text) => createHash('sha256').update(text).digest('base64');

/** Of which version the page and the main module are that run now. */
export const running = (page) => page.evaluate(() => {
  const { page: html, main } = document.documentElement.dataset;
  return { page: html ? 'other' : 'usual', main: main ? 'other' : 'usual' };
});

/** Of which versions the files are that each storage has: { other: ['other'] } is well. */
export const stored = (page) => page.evaluate(async ({ addresses, mark }) => {
  const found = {};
  for (const name of await caches.keys()) {
    const cache = await caches.open(name);
    const versions = new Set();
    for (const address of addresses) {
      const text = await (await cache.match(address))?.text();
      if (text) versions.add(text.includes(mark) ? 'other' : 'usual');
    }
    found[name.startsWith('other') ? 'other' : 'usual'] = [...versions];
  }
  return found;
}, { addresses: Object.keys(CHANGES).filter((one) => one !== '/js/main.js'), mark: MARK });
