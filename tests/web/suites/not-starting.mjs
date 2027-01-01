// A first visit in which a file does not come: the page never stays blank
// without a word.

import assert from 'node:assert/strict';

import { MODULE, startStarting } from '../lib/starting.mjs';
import { sleep } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end } = world;
const { testNew } = await startStarting(world);

const look = (page) => page.evaluate(() => {
  const all = [...document.querySelectorAll('#screen, #screen *')];
  return all.map((one) => {
    const { color, backgroundColor, font, padding } = getComputedStyle(one);
    const { x, y, width, height } = one.getBoundingClientRect();
    return [one.tagName, one.className, one.children.length ? '' : one.textContent, color, backgroundColor, font, padding, x, y, width, height].join(' ');
  });
});

await testNew('one module breaks: said in the same words and look as when the server does not answer', async ({ page, open, fails }) => {
  network.rule('GET', new RegExp(MODULE), 'cut', 99);
  await open();
  await fails();
  assert.ok(await page.evaluate(() => document.activeElement.id === 'screen'));
  const early = await look(page);
  network.clear();
  network.rule('GET', /\/api\/session/, 'cut', 99);
  await open();
  await fails();
  assert.deepEqual(early, await look(page));
}, { patient: true });

await testNew('one module has no answer and then the whole network: nothing loads by itself, and Zkusit znovu works when the network does', async ({ page, loads, open, fails, retry, runs }) => {
  network.rule('GET', new RegExp(MODULE), 'hold', 99);
  await open();
  await fails();
  await sleep(2500);
  for (const action of ['cut', 'hold']) {
    network.clear();
    network.rule('GET', /./, action, 999);
    await retry();
    await page.locator('#screen button[aria-busy="false"]').waitFor({ timeout: 15_000 });
    await fails();
  }
  assert.ok(loads() <= 1);
  network.clear();
  await retry();
  await runs();
});

await testNew('the reload itself has no answer: Zkusit znovu works again', async ({ page, open, fails, runs }) => {
  network.rule('GET', new RegExp(MODULE), 'cut', 99);
  await open();
  await fails();
  network.clear();
  // The first one only asks whether anything would come.
  network.rule('GET', /^\/$/, 'slow', 1);
  const reload = network.rule('GET', /^\/$/, 'hold', 1);
  // Both taps from the page: Playwright waits with its own until the reload ends.
  await page.evaluate(() => {
    const button = document.querySelector('#screen button');
    button.click();
    setTimeout(() => button.click(), 2000);
  });
  await runs();
  assert.equal(reload.hits, 1);
});

await testNew('a file comes after 33 s of silence: nothing is said', async ({ page, open, runs }) => {
  await page.addInitScript(() => {
    globalThis.said = false;
    new MutationObserver(() => { globalThis.said ||= document.body?.innerText.includes('Nejde to načíst') ?? false; }).observe(document, { childList: true, subtree: true });
  });
  network.rule('GET', new RegExp(MODULE), 'slow', 1, 33_000);
  await open();
  await runs();
  assert.equal(await page.evaluate(() => globalThis.said), false);
}, { patient: true });

await testNew('the app starts after all, also while Zkusit znovu waits: the message goes and the app stays', async ({ page, loads, open, fails, retry, runs }) => {
  network.rule('GET', new RegExp(MODULE), 'slow', 1, 12_000);
  await open();
  await fails();
  network.rule('GET', /^\/$/, 'slow', 1, 9000);
  await retry();
  await runs();
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  await sleep(9000);
  await runs();
  assert.ok(loads() <= 1);
});

await testNew('something before the app wants a login: Zkusit znovu leads there', async ({ page, open, fails, retry }) => {
  network.rule('GET', new RegExp(MODULE), 'cut', 99);
  await open();
  await fails();
  await page.route(/127\.0\.0\.1:\d+\/$/, (route) => route.fulfill({ status: 401, contentType: 'text/plain', body: 'Login of the proxy' }));
  await retry();
  await page.getByText('Login of the proxy').waitFor();
});

await testNew('the watch itself has no answer: the app starts', async ({ open, runs }) => {
  network.rule('GET', /\/js\/start-watch\.js/, 'hold', 1);
  await open();
  await runs();
});

await testNew('a narrow phone with large letters: nothing sticks out', async ({ page, open, fails }) => {
  await page.route('**/css/app.css', async (route) => {
    const answer = await route.fetch();
    await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
  });
  network.rule('GET', new RegExp(MODULE), 'cut', 99);
  await open();
  await fails();
  assert.ok(await page.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize) > 30));
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
}, { viewport: { width: 320, height: 568 } });

await end();
