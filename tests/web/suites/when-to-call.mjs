// The sentence that says when not to wait: at every strong trouble, at once,
// also without a signal, and never in the way.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, troubles, addEntry, startOver, go, button, dialogButton, settled, noDialog } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
const said = (where = '') => page.locator(`${where} .calling`);
const words = async (where) => (await said(where).innerText()).replace(/\u00a0/g, ' ');
const RIGHT = /^Nečekej a volej 155 nebo 112, když je bolest .*zvracíš, máš horečku nebo zimnici, .*žloutne kůže či oči\. Když bolest trvá déle než půl hodiny, zavolej hned lékaři/;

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
  assert.match(await words('.upset'), RIGHT);
  assert.equal(await page.locator('dialog').count(), 0, 'no window');
  assert.match(await page.locator('#announced').textContent(), /Nečekej/);
  assert.deepEqual(await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getAttribute('href'))), ['tel:155', 'tel:112']);
  for (const { width, height } of await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()))) {
    assert.ok(width >= 40 && height >= 40, `${width} x ${height}`);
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
  assert.match(await words('dialog'), RIGHT);
  await settled();
  await shot('list');
  await button('trochu').click();
  assert.equal(await said('dialog').count(), 0);
  await button('hodně').click();
  await dialogButton('Zapsat').click();
  await noDialog();
  await until(async () => assert.equal((await troubles())[0]?.strength, 3));
  await said('.day').waitFor();
  assert.match(await words('.day'), RIGHT);
  await said().scrollIntoViewIfNeeded();
  await shot('den');
});

await test('a day of last week is only a record', async () => {
  await api('POST', '/troubles', { key: newKey(), date: day(-6), time: '15:00', strength: 3 });
  await go(`/den/${day(-6)}`);
  await page.locator('.meal', { hasText: 'Potíže' }).waitFor();
  assert.equal(await said().count(), 0);
});

await end();
