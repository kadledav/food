// The phone has lost all files of the app and downloads them again. A network
// that is slow but works must bring the app, however long that takes.

import assert from 'node:assert/strict';

import { lose, startStarting } from '../lib/starting.mjs';
import { sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end } = world;
const { testKept } = await startStarting(world);

const FILES = /^\/(?!api\/|sw\.js)/;
/** The worker without any limit needed about 50 s for either. */
const LONG = { timeout: 75_000 };

/** Whether the message was ever there. */
const watchMessage = (page) => page.addInitScript(() => {
  globalThis.said = false;
  new MutationObserver(() => { globalThis.said ||= document.body?.innerText.includes('Nejde to načíst') ?? false; }).observe(document, { childList: true, subtree: true });
});

for (const [name, slow] of [
  ['every answer takes 2 s', () => network.rule('GET', FILES, 'slow', 999, 2000)],
  ['25 kB a second for all', () => { network.speed = 25_000; }],
]) {
  await testKept(`${name}: it starts, without a message, and all is kept`, async ({ page, open, runs }) => {
    await watchMessage(page);
    await lose(page);
    slow();
    const from = Date.now();
    await open();
    await page.locator('.left').waitFor(LONG);
    console.log(`         started after ${Math.round((Date.now() - from) / 1000)} s`);
    assert.equal(await page.evaluate(() => globalThis.said), false);
    network.clear();
    // What only the page asks for comes a moment later.
    await sleep(1000);
    network.rule('GET', FILES, 'cut', 999);
    await open();
    await runs();
  });
}

await testKept('one large file at 4 kB a second: it comes, and while it does nothing is said', async ({ page, open, runs }) => {
  await watchMessage(page);
  await lose(page, ['/js/basic-foods-list.js', '/video/napoveda.jpg']);
  network.speed = 4000;
  await open();
  await page.locator('.left').waitFor(LONG);
  assert.equal(await page.evaluate(() => globalThis.said), false);
  assert.ok(await page.evaluate(async () => (await (await fetch('/video/napoveda.jpg')).blob()).size) > 100_000);
  network.clear();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testKept('the signal goes in the middle: the next try goes on from there', async ({ page, open, fails, retry, runs }) => {
  await lose(page);
  network.rule('GET', FILES, 'slow', 50, 500);
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await sleep(4000);
  await fails();
  const keptNow = () => page.evaluate(async () => (await (await caches.open((await caches.keys())[0])).keys()).map(({ url }) => new URL(url).pathname));
  await until(async () => assert.ok((await keptNow()).length >= 40));
  const kept = await keptNow();
  network.clear();
  network.seen = [];
  await retry();
  await runs();
  assert.deepEqual(kept.filter((one) => network.seen.includes(`GET ${one}`)), []);
});

await end();
