// The sentence that says when not to wait: at every strong trouble, at once,
// also without a signal, and never in the way.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, troubles, addEntry, startOver, go, button, dialogButton, settled, noDialog, onAnotherPhone } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
const said = (where = '') => page.locator(`${where} .calling`);
const words = async (where) => (await said(where).innerText()).replace(/\u00a0/g, ' ').replace(/\s+/g, ' ');
const RIGHT = 'Nečekej a volej 155 nebo 112 náhlá prudká bolest bolest do zad se zvracením horečka nebo zimnice žloutne ti kůže nebo oči Bolest déle než půl hodiny: hned k lékaři nebo na pohotovost.';
/** Is it whole on the screen? */
const isSeen = (locator) => locator.evaluate((element) => {
  const { top, bottom } = element.getBoundingClientRect();
  return top >= 0 && bottom <= innerHeight;
});

await startOver();
const meal = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [item('kuře', 150, 200, 40, 0, 3, 6)]);

await test('at a meal it comes with the strongest one and without a signal', async () => {
  await go(`/zaznam/${day()}/${meal.id}`);
  network.down = true;
  await button('Nesedlo mi to').click();
  await button('dost').click();
  await until(async () => assert.equal(await button('dost').getAttribute('aria-pressed'), 'true'));
  assert.equal(await said().count(), 0);
  await button('hodně').click();
  await said('.upset').waitFor();
  assert.equal(await words('.upset'), RIGHT);
  assert.equal(await page.locator('dialog').count(), 0, 'no window');
  assert.match(await page.locator('#announced').textContent(), /Nečekej/);
  assert.deepEqual(await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getAttribute('href'))), ['tel:155', 'tel:112']);
  for (const { width, height } of await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()))) {
    assert.ok(width >= 44 && height >= 44, `${width} x ${height}`);
  }
  await said().scrollIntoViewIfNeeded();
  await shot('jidlo');
  network.down = false;
  await until(async () => assert.equal((await api('GET', `/entries/${meal.id}`)).trouble?.strength, 3), 40_000);
});

await test('without a meal it does not hold up the writing', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Potíže').click();
  await button('hodně').click();
  await said('dialog').waitFor();
  assert.equal(await words('dialog'), RIGHT);
  await settled();
  await shot('list');
  assert.ok(await isSeen(dialogButton('Zapsat')), 'the button to write it down is on the screen');
  await button('trochu').click();
  assert.equal(await said('dialog').count(), 0);
  await button('hodně').click();
  await dialogButton('Zapsat').click();
  await noDialog();
  await until(async () => assert.equal((await troubles())[0]?.strength, 3));
  await said('.day').waitFor();
  assert.equal(await words('.day'), RIGHT);
  await said().scrollIntoViewIfNeeded();
  await shot('den');
});

await test('large text on a small phone: whole words, and the button can be reached', async () => {
  const enlarge = (other) => other.route('**/css/app.css', async (route) => {
    const file = await route.fetch();
    route.fulfill({ response: file, body: (await file.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
  });
  for (const viewport of [{ width: 402, height: 874 }, { width: 320, height: 568 }]) {
    await onAnotherPhone({ viewport }, async (other) => {
      await button('Jinak', {}, other).click();
      await button('Potíže', { exact: true }, other).click();
      await button('hodně', { exact: true }, other).click();
      await other.locator('dialog .calling').waitFor();
      assert.ok(await other.evaluate(() => [...document.querySelectorAll('dialog *')].every((one) => one.getBoundingClientRect().right <= innerWidth + 1)));
      await other.locator('dialog .calling').scrollIntoViewIfNeeded();
      if (SHOTS) await other.screenshot({ path: `${SHOTS}/list-velky-${viewport.width}.png` });
      await dialogButton('Zapsat', other).scrollIntoViewIfNeeded();
      assert.ok(await isSeen(dialogButton('Zapsat', other)));
      await dialogButton('Zavřít', other).click();
    }, enlarge);
  }
});

await test('a day of last week is only a record', async () => {
  await api('POST', '/troubles', { key: newKey(), date: day(-6), time: '15:00', strength: 3 });
  await go(`/den/${day(-6)}`);
  await page.locator('.meal', { hasText: 'Potíže' }).waitFor();
  assert.equal(await said().count(), 0);
});

await end();
