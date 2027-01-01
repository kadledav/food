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

await testNew('a late start: the message goes as soon as the modules run, also when the data are late', async ({ page, loads, open, fails, runs }) => {
  network.rule('GET', new RegExp(MODULE), 'slow', 1, 13_000);
  network.rule('GET', /\/api\/session/, 'slow', 1, 4000);
  await open();
  await fails();
  await page.waitForFunction(() => 'runs' in document.documentElement.dataset);
  await page.getByText('Nejde to načíst').waitFor({ state: 'detached', timeout: 2000 });
  await runs();
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  assert.ok(loads() <= 1);
});

for (const [name, action] of [['breaks', 'cut'], ['is silent', 'hold']]) {
  await testNew(`the network ${name} for good: Zkusit znovu leaves the message there and can be pressed again`, async ({ page, open, fails, retry, runs }) => {
    network.rule('GET', new RegExp(MODULE), 'hold', 99);
    await open();
    await fails();
    network.clear();
    network.rule('GET', /./, action, 999);
    for (let times = 0; times < 2; times++) {
      await retry();
      await page.locator('#screen button:not([aria-busy])').waitFor({ timeout: 5000 });
      await fails();
    }
    network.clear();
    await retry();
    await runs();
  });
}

await testNew('a slow network is no trouble: files come all the time', async ({ page, open }) => {
  await page.addInitScript(() => {
    globalThis.said = false;
    new MutationObserver(() => { globalThis.said ||= document.body?.innerText.includes('Nejde to načíst') ?? false; }).observe(document, { childList: true, subtree: true });
  });
  network.rule('GET', /./, 'slow', 9999, 500);
  const from = Date.now();
  await open();
  await page.locator('.left').waitFor({ timeout: 40_000 });
  assert.ok(Date.now() - from > 11_000, 'the start was not slow');
  assert.equal(await page.evaluate(() => globalThis.said), false);
});

await testNew('the styles have no answer: asked for once more, and the app is seen', async ({ page, open, runs }) => {
  network.rule('GET', /\/css\/app\.css/, 'hold', 1);
  await open();
  await runs();
  await page.waitForFunction(() => performance.getEntriesByName('first-contentful-paint').length > 0 && getComputedStyle(document.body).fontFamily.includes('system-ui'), null, { timeout: 13_000 });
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
