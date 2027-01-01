// The app kept in the phone, when the service worker or its storage fails.

import assert from 'node:assert/strict';

import { hurried, MODULE, startStarting } from '../lib/starting.mjs';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end, entries } = world;
const { testNew, testKept } = await startStarting(world);

/** Every file but not the data. */
const FILES = /^\/(?!api\/)/;
const HANDLER = 'async function kept(pathname) {\n  try {';

/** The worker does this first whenever it looks for a file. */
const meddle = (what) => {
  network.rewrite = (path, text) => {
    if (path !== '/sw.js') return hurried(path, text);
    assert.ok(text.includes(HANDLER));
    return text.replace(HANDLER, `${HANDLER} ${what}`);
  };
};

/** Writes a meal that waits to be sent. */
const writeMeal = (page) => page.evaluate(async () => {
  const { user } = await (await fetch('/api/session')).json();
  const { storeJob } = await import('/js/device.js');
  const now = new Date();
  const date = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, '0')).join('-');
  await storeJob({
    key: crypto.randomUUID(), user: user.id, kind: 'meal', state: 'waiting', created: Date.now(), note: 'chléb',
    moment: { date, time: '08:00' }, problem: null, small: null, large: null,
  });
  localStorage.setItem('zkouska', 'rozepsané');
});

const startsAlone = async ({ open, runs }) => {
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
};

await testNew('the worker never answers for one module: said, Zkusit znovu starts the app, and nothing kept or written is lost', async (phone) => {
  const { page, open, runs, kept, fails, retry } = phone;
  meddle(`if (pathname === '${MODULE}' && !self.once) { self.once = true; await new Promise(() => {}); }`);
  await open();
  await runs();
  await kept();
  await open();
  await fails();
  await writeMeal(page);
  await retry();
  await runs();
  await until(async () => assert.equal((await entries()).length, 1));
  assert.equal(await page.evaluate(() => localStorage.getItem('zkouska')), 'rozepsané');
  await startsAlone(phone);
});

for (const [what, how] of [
  ['the storage', "caches.open = () => Promise.reject(new Error('no storage'));"],
  ['a file in it', "Cache.prototype.match = () => Promise.resolve({ headers: new Headers(), blob: () => Promise.reject(new Error('no file')) });"],
]) {
  await testNew(`${what} refuses: the files come from the server`, async ({ open, runs, kept }) => {
    meddle(how);
    await open();
    await runs();
    await kept();
    await open();
    await runs();
  });
}

await testKept('the worker dropped and registered again keeps all files', async (phone) => {
  const { page, open, runs, kept } = phone;
  await page.evaluate(async () => {
    for (const worker of await navigator.serviceWorker.getRegistrations()) await worker.unregister();
  });
  await open();
  await runs();
  await kept();
  await startsAlone(phone);
});

await end();
