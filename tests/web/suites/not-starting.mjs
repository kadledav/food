// A first visit in which a file does not come: the page never stays blank
// without a word.

import assert from 'node:assert/strict';

import { MODULE, startStarting } from '../lib/starting.mjs';
import { sleep, until } from '../lib/time.mjs';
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

for (const [name, action] of [['has no answer', 'hold'], ['breaks', 'cut']]) {
  await testNew(`one module ${name}: it is said, nothing loads by itself, and Zkusit znovu starts the app`, async ({ page, loads, open, fails, retry, runs }) => {
    network.rule('GET', new RegExp(MODULE), action, 99);
    await open();
    await fails();
    assert.ok(await page.evaluate(() => document.activeElement.id === 'screen'));
    await sleep(2500);
    assert.ok(loads() <= 1);
    network.clear();
    await retry();
    await runs();
    await until(async () => assert.equal(await page.evaluate(() => sessionStorage.length), 0));
  });
}

await testNew('the same words and look as when the server does not answer', async ({ page, open, fails }) => {
  network.rule('GET', new RegExp(MODULE), 'cut', 99);
  await open();
  await fails();
  const early = await look(page);
  network.clear();
  network.rule('GET', /\/api\/session/, 'cut', 99);
  await open();
  await fails();
  assert.deepEqual(early, await look(page));
});

await testNew('a late start: the message goes and nothing of it stays', async ({ page, loads, open, fails, runs }) => {
  network.rule('GET', new RegExp(MODULE), 'slow', 1, 9000);
  await open();
  await fails();
  await runs();
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  await sleep(1500);
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  assert.equal(await page.evaluate(() => sessionStorage.length), 0);
  assert.ok(loads() <= 1);
});

await testNew('a slow network is no trouble: files come all the time', async ({ page, open }) => {
  await page.addInitScript(() => {
    globalThis.said = false;
    new MutationObserver(() => { globalThis.said ||= document.body?.innerText.includes('Nejde to načíst') ?? false; }).observe(document, { childList: true, subtree: true });
  });
  network.rule('GET', /./, 'slow', 9999, 400);
  const from = Date.now();
  await open();
  await page.locator('.left').waitFor({ timeout: 40_000 });
  assert.ok(Date.now() - from > 7000, 'the start was not slow');
  assert.equal(await page.evaluate(() => globalThis.said), false);
});

await testNew('the styles have no answer: asked for once more, and the app is seen', async ({ page, open, runs }) => {
  network.rule('GET', /\/css\/app\.css/, 'hold', 1);
  await open();
  await runs();
  await page.waitForFunction(() => performance.getEntriesByName('first-contentful-paint').length > 0 && getComputedStyle(document.body).fontFamily.includes('system-ui'), null, { timeout: 9000 });
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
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
