// Food that was eaten long ago and is found by its name, not offered by itself.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, addMeal, addPhotoEntry, go, goAnew, button, settled } = await start();

const field = page.locator('#again-search');
const meals = page.locator('.again-list').first().locator('li');
/** How many times the page asked for the whole year. */
let asked = 0;
page.on('request', (request) => { if (request.url().endsWith('/api/eaten')) asked += 1; });
const found = async () => (await page.locator('.again-list strong').allInnerTexts()).map((title) => title.replace(/\u00a0/g, ' '));

await addPhotoEntry({ hue: 30, title: 'Škvrňátka na smetaně', date: day(-300), time: '12:00', meal: 'lunch', items: [item('škvrňátka', 400, 700, 35, 60, 28)] });
await addMeal('skvrnatka na smetane', 21, 'lunch', { date: day(-200) });
const cake = await addMeal('Makový hrbolák', 14, 'afternoon_snack', { date: day(-150), items: [item('makový hrbolák', 120, 380, 7, 48, 14)] });
await addMeal('Rajská polévka', 4);

await test('the list has only what is eaten lately, typing finds the whole year', async () => {
  await go(`/znovu/${day()}`);
  await settled();
  assert.deepEqual(await found(), ['Rajská polévka']);
  assert.equal(asked, 0, 'nobody looks for anything');
  await field.fill('škvrňátky');
  await until(async () => assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']));
  assert.match((await meals.first().innerText()).replace(/\u00a0/g, ' '), /21 g tuku/, 'as it was the last time');
  await field.fill('hrbolákem');
  await until(async () => assert.deepEqual(await found(), ['Makový hrbolák', 'makový hrbolák']));
  await field.fill('');
  await until(async () => assert.deepEqual(await found(), ['Rajská polévka']));
  assert.equal(asked, 1, 'once is enough');
});

await test('one tap writes it today', async () => {
  await go(`/znovu/${day()}/hledat`);
  await field.fill('hrbolak');
  await page.locator('button.again', { hasText: 'Makový hrbolák' }).click();
  await page.locator('.just-written .written').waitFor();
  await until(async () => assert.ok((await api('GET', `/days/${day()}`)).entries.some(({ title }) => title === 'Makový hrbolák')));
});

await test('while the year is on the way nobody says that there is nothing', async () => {
  await page.route('**/api/eaten', async (route) => {
    await new Promise((resolve) => { setTimeout(resolve, 600); });
    await route.continue();
  });
  await page.evaluate(() => localStorage.clear());
  await goAnew(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.getByText('Hledám i ve starších jídlech…').waitFor();
  await until(async () => assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']));
  await field.fill('xyz');
  await page.getByText('Nic takového tu není.').waitFor();
  await page.unroute('**/api/eaten');
});

await test('without a signal it finds what the phone knows, and says so', async () => {
  network.down = true;
  await go('/');
  await go(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.getByText(/Hledá se jen v\stom, co telefon zná\./).waitFor();
  assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']);
  network.down = false;
});

await test('what was deleted is not found on the next visit', async () => {
  for (const { id, title } of (await api('GET', `/days/${day()}`)).entries) if (title === 'Makový hrbolák') await api('DELETE', `/entries/${id}`);
  await api('DELETE', `/entries/${cake.id}`);
  await go('/');
  await go(`/znovu/${day()}/hledat`);
  await field.fill('hrbolak');
  await until(async () => assert.deepEqual(await found(), []));
  await page.getByText('Nic takového tu není.').waitFor();
  assert.equal(await button('Hledat výrobky').count(), 1);
});

await test('its food opens in a new meal', async () => {
  await go(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.locator('a.again', { hasText: 'škvrňátka' }).click();
  await page.waitForURL(/novy/);
  await until(async () => assert.ok((await page.locator('main input').evaluateAll((all) => all.map(({ value }) => value))).includes('škvrňátka')));
});

await end();
