// The app kept in the phone, when the service worker or its storage fails.

import assert from 'node:assert/strict';

import { MODULE, startStarting } from '../lib/starting.mjs';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end, entries } = world;
const { testNew, testKept } = await startStarting(world);

/** Every file but not the data. */
const FILES = /^\/(?!api\/)/;
const HANDLER = 'event.respondWith((async () => {';

/** The files in the storage of the worker, which it has under its version. */
const change = (page, how) => page.evaluate(async ([path, how]) => {
  const [version] = await caches.keys();
  const cache = await caches.open(version);
  if (how === 'without all') await caches.delete(version);
  else if (how === 'without one') await cache.delete(path);
  else await cache.put(path, new Response('', { status: 500 }));
}, [MODULE, how]);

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

for (const [name, how] of [['refuses', "return new Response('', { status: 500 })"], ['never answers for', 'await new Promise(() => {})']]) {
  await testNew(`the worker ${name} one module: it is said, and Zkusit znovu starts the app`, async ({ open, runs, kept, fails, retry }) => {
    network.rewrite = (path, text) => {
      if (path !== '/sw.js') return null;
      assert.ok(text.includes(HANDLER));
      return text.replace(HANDLER, `${HANDLER} if (pathname === '${MODULE}' && !self.once) { self.once = true; ${how}; }`);
    };
    await open();
    await runs();
    await kept();
    await open();
    await fails();
    await retry();
    await runs();
  });
}

await testKept('all files kept, the network silent: starts at once', async ({ open, runs }) => {
  const rule = network.rule('GET', FILES, 'hold', 999);
  await open();
  await runs();
  assert.equal(rule.hits, 0);
});

await testKept('one file lost and no answer: said, then the app starts and has the file again', async ({ page, open, runs, fails, retry }) => {
  await change(page, 'without one');
  network.rule('GET', new RegExp(MODULE), 'hold', 1);
  await open();
  await fails();
  await retry();
  await runs();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testKept('all files lost: they are put back, and the app starts without a signal', async ({ page, open, runs }) => {
  await change(page, 'without all');
  await open();
  await runs();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testNew('the storage refuses: the files come from the server', async ({ open, runs, kept }) => {
  network.rewrite = (path, text) => (path === '/sw.js' ? text.replace(HANDLER, `caches.open = () => Promise.reject(new Error('no storage')); ${HANDLER}`) : null);
  await open();
  await runs();
  await kept();
  await open();
  await runs();
});

await testKept('a spoilt file: the second Zkusit znovu gets by the worker, and nothing written is lost', async ({ page, open, runs, kept, fails, retry }) => {
  await change(page, 'spoilt');
  await open();
  await fails();
  await writeMeal(page);
  await retry();
  await fails();
  assert.equal((await entries()).length, 0);
  await retry();
  await runs();
  await until(async () => assert.equal((await entries()).length, 1));
  assert.equal(await page.evaluate(() => localStorage.getItem('zkouska')), 'rozepsané');
  // The worker is back with good files.
  await kept();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testKept('a spoilt file without a signal: the worker stays however many times it is tried', async ({ page, open, fails, retry }) => {
  await change(page, 'spoilt');
  network.rule('GET', FILES, 'cut', 999);
  network.rule('HEAD', FILES, 'cut', 999);
  await open();
  for (let times = 0; times < 2; times++) {
    await fails();
    await retry();
  }
  await fails();
  assert.equal(await page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length), 1);
});

await testKept('the worker dropped and registered again keeps all files', async ({ page, open, runs, kept }) => {
  await page.evaluate(async () => {
    for (const worker of await navigator.serviceWorker.getRegistrations()) await worker.unregister();
  });
  await open();
  await runs();
  await kept();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await end();
