// The app kept in the phone, when the service worker or its storage fails.

import assert from 'node:assert/strict';

import { lose, MODULE, startStarting } from '../lib/starting.mjs';
import { sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end, entries } = world;
const { testNew, testKept } = await startStarting(world);

/** Every file but not the data. */
const FILES = /^\/(?!api\/)/;
const HANDLER = 'async function answer(path) {';

/** A file in the storage of the worker is wrong. */
const spoil = (page) => page.evaluate(async (path) => {
  const [version] = await caches.keys();
  await (await caches.open(version)).put(path, new Response('', { status: 500 }));
}, MODULE);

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
      return text.replace(HANDLER, `${HANDLER} if (path === '${MODULE}' && !self.once) { self.once = true; ${how}; }`);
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
  await lose(page, [MODULE]);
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
  await lose(page);
  await open();
  await runs();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testNew('the storage refuses: the files come from the server', async ({ open, runs, kept }) => {
  network.rewrite = (path, text) => (path === '/sw.js' ? text.replace(HANDLER, `${HANDLER} caches.open = () => Promise.reject(new Error('no storage'));`) : null);
  await open();
  await runs();
  await kept();
  await open();
  await runs();
});

/** The worker is there, and the app starts without a signal. */
const startsAlone = async ({ page, open, runs }) => {
  const rule = network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
  rule.times = 0;
  assert.equal(await page.evaluate(async () => (await navigator.serviceWorker.getRegistrations()).length), 1);
};

await testKept('a spoilt file, also with another tab open: Zkusit znovu mends it, and nothing written is lost', async (phone) => {
  const { page, open, runs, fails, retry } = phone;
  const other = await page.context().newPage();
  await other.goto(network.url);
  await other.locator('.left').waitFor();
  await spoil(page);
  await open();
  await fails();
  await other.evaluate(() => { document.title = 'untouched'; });
  await writeMeal(page);
  await retry();
  await runs();
  await until(async () => assert.equal((await entries()).length, 1));
  assert.equal(await page.evaluate(() => localStorage.getItem('zkouska')), 'rozepsané');
  assert.equal(await other.title(), 'untouched');
  await startsAlone(phone);
});

await testKept('a spoilt file without a signal: tried again and again, the worker and its files stay', async (phone) => {
  const { page, open, fails, retry, runs } = phone;
  await spoil(page);
  network.rule('GET', FILES, 'cut', 999);
  await open();
  for (let times = 0; times < 2; times++) {
    await fails();
    await retry();
    await sleep(1000);
  }
  await fails();
  network.clear();
  await retry();
  await runs();
  await startsAlone(phone);
});

await testKept('the app runs and waits for the data: the watch says nothing', async (phone) => {
  const { page, open } = phone;
  await page.evaluate(() => localStorage.clear());
  network.rule('GET', /^\/api\//, 'hold', 999);
  await open();
  await sleep(9000);
  assert.ok(await page.evaluate(() => 'runs' in document.documentElement.dataset));
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  network.clear();
  await startsAlone(phone);
});

await testNew('the page has older modules, which do not say that they run: nothing is drawn over the app', async ({ page, open, runs, kept }) => {
  const sign = "document.documentElement.dataset.runs = '';";
  network.rewrite = (path, text) => {
    if (path !== '/js/main.js') return null;
    assert.ok(text.includes(sign));
    return text.replace(sign, '');
  };
  await open();
  await runs();
  await kept();
  await open();
  await runs();
  await sleep(8000);
  await runs();
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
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
