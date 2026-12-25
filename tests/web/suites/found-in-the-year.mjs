// Food that was eaten long ago and is found by its name, not offered by itself.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, addMeal, addPhotoEntry, go, goAnew, button, settled } = await start();

const field = page.locator('#again-search');
const meals = page.locator('.again-list').first().locator('li');
/** How many times the whole year was sent, and how many times it was only the same as before. */
const sent = { all: 0, same: 0 };
page.on('response', (response) => { if (/\/api\/eaten(\?|$)/.test(response.url())) sent[response.status() === 204 ? 'same' : 'all'] += 1; });
const plainText = (text) => text.replace(/\u00a0/g, ' ');
const row = (name) => page.locator('.again-list li', { has: page.getByText(name, { exact: true }) });
const reads = (name, words) => until(async () => assert.match(plainText(await row(name).innerText()), words));
const look = async (text) => { await go('/'); await go(`/znovu/${day()}/hledat`); await field.fill(text); };
/** Written with the same day and time, as a correction from elsewhere does it. */
const correct = (entry, fat, flags) => api('PUT', `/entries/${entry.id}`, {
  revision: entry.revision, date: entry.date, time: entry.time, meal: entry.meal, title: entry.title, flags,
  items: entry.items.map(({ name, grams, kcal, protein, carbs }) => ({ name, grams, kcal, protein, carbs, fat })),
});
const valuesOnPage = () => page.locator('main input').evaluateAll((all) => all.map(({ value }) => value));
const writtenToday = async (title) => (await api('GET', `/days/${day()}`)).entries.find((entry) => entry.title === title);
const found = async () => (await page.locator('.again-list strong').allInnerTexts()).map((title) => title.replace(/\u00a0/g, ' '));

await addPhotoEntry({ hue: 30, title: 'Škvrňátka na smetaně', date: day(-300), time: '12:00', meal: 'lunch', items: [item('škvrňátka', 400, 700, 35, 60, 28)] });
await addMeal('skvrnatka na smetane', 21, 'lunch', { date: day(-200) });
const cake = await addMeal('Makový hrbolák', 14, 'afternoon_snack', { date: day(-150), items: [item('makový hrbolák', 120, 380, 7, 48, 14)] });
await addMeal('Rajská polévka', 4);

await test('the list has only what is eaten lately, typing finds the whole year', async () => {
  await go(`/znovu/${day()}`);
  await settled();
  assert.deepEqual(await found(), ['Rajská polévka']);
  assert.deepEqual(sent, { all: 0, same: 0 }, 'nobody looks for anything');
  await field.fill('škvrňátky');
  await until(async () => assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']));
  assert.match((await meals.first().innerText()).replace(/\u00a0/g, ' '), /21 g tuku/, 'as it was the last time');
  await field.fill('hrbolákem');
  await until(async () => assert.deepEqual(await found(), ['Makový hrbolák', 'makový hrbolák']));
  await field.fill('');
  await until(async () => assert.deepEqual(await found(), ['Rajská polévka']));
  assert.equal(sent.all, 1, 'once is enough');
  await go('/');
  await go(`/znovu/${day()}/hledat`);
  await settled();
  assert.deepEqual([sent.all, sent.same > 0], [1, true], 'nothing has changed');
});

await test('one tap writes it today', async () => {
  await go(`/znovu/${day()}/hledat`);
  await field.fill('hrbolak');
  await page.locator('button.again', { hasText: 'Makový hrbolák' }).click();
  await page.locator('.just-written .written').waitFor();
  await until(async () => assert.ok((await api('GET', `/days/${day()}`)).entries.some(({ title }) => title === 'Makový hrbolák')));
});

await test('while the year is on the way nobody says that there is nothing', async () => {
  await page.route('**/api/eaten*', async (route) => {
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
  await page.unroute('**/api/eaten*');
});

await test('without a signal it finds what the phone knows, and says so', async () => {
  network.down = true;
  await go('/');
  await go(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.getByText(/Hledá se jen v\stom, co telefon zná\./).waitFor();
  assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']);
  await reads('skvrnatka na smetane', /hodnoty k \d+\. \d+\./);
  await reads('škvrňátka', /hodnoty k \d+\. \d+\./);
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

await test('names that differ only in case or accents do not hide each other', async () => {
  for (const ago of [60, 61, 62]) await addMeal('Snídaně', 3, 'breakfast', { date: day(-ago), items: [item('mlžník bílý', 100, 60, 4, 5, 3)] });
  await addMeal('Svačina', 10, 'lunch', { date: day(-1), items: [item('Mlžník bílý', 100, 120, 4, 5, 10)] });
  await look('mlznik bily');
  await reads('mlžník bílý', /3 g tuku/);
  await reads('Mlžník bílý', /10 g tuku/);
  await go(`/novy/${day()}`);
  await page.locator('#add-search').fill('mlznik bily');
  await until(async () => assert.deepEqual((await page.locator('.offer strong').allInnerTexts()).map(plainText).sort(), ['Mlžník bílý', 'mlžník bílý'].sort()));
  await page.keyboard.press('Escape');
});

const corrected = await addMeal('Hrabětina', 3, 'lunch', { date: day(-200), items: [item('hrabětina', 100, 100, 5, 10, 3)] });

await test('a correction from elsewhere is seen by who stays on the screen', async () => {
  await look('hrabetina');
  await reads('hrabětina', /3 g tuku$/);
  await correct(corrected, 30, ['fried']);
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await reads('hrabětina', /30 g tuku$/);
});

await test('a corrected food is never written as the phone knew it before', async () => {
  const [entry] = (await api('GET', `/days/${day(-200)}`)).entries.filter(({ title }) => title === 'Hrabětina');
  await correct(entry, 4, []);
  await look('hrabetina');
  await reads('hrabětina', /4 g tuku$/);
  await go('/');
  const [now] = (await api('GET', `/days/${day(-200)}`)).entries.filter(({ title }) => title === 'Hrabětina');
  await correct(now, 30, ['fried']);
  const held = network.rule('GET', /\/api\/eaten(\?|$)/, 'slow', 1, 4000);
  await go(`/znovu/${day()}/hledat`);
  await field.fill('hrabetina');
  await reads('Hrabětina', /4 g tuku, 100 kcal\s*hodnoty k \d+\. \d+\./);
  await page.getByText(/Hledám i\sve starších jídlech…/).waitFor();
  await page.locator('a.again', { hasText: 'hrabětina' }).click();
  await until(async () => assert.ok((await valuesOnPage()).includes('30')));
  assert.equal(held.hits, 1);
  await button('Uložit').click();
  await until(async () => {
    const { flags, items } = await writtenToday('hrabětina');
    assert.deepEqual([flags, items[0].fat], [['fried'], 30]);
  });
});

await test('without a signal the food opens with its date and is checked before it is saved', async () => {
  const old = await addMeal('Trnkanec', 3, 'lunch', { date: day(-190), items: [item('trnkanec', 100, 100, 5, 10, 3)] });
  await look('trnkanec');
  await reads('trnkanec', /3 g tuku$/);
  await correct(old, 31, ['fried']);
  network.down = true;
  await look('trnkanec');
  await page.locator('a.again', { hasText: 'trnkanec' }).click();
  await page.getByText(/Hodnoty pro „trnkanec“ zná telefon k\s\d+\.\s\d+\., novější se teď nepodařilo načíst\./).waitFor();
  assert.ok((await valuesOnPage()).includes('3'));
  network.down = false;
  await button('Uložit').click();
  await page.getByText(/V\sdeníku má „trnkanec“ teď jiné hodnoty: 100\sg, 100\skcal, 31\sg tuku\./).waitFor();
  assert.equal(await writtenToday('trnkanec'), undefined);
  // The person has seen it and may still want it as it is.
  await button('Uložit').click();
  await until(async () => assert.equal((await writtenToday('trnkanec')).items[0].fat, 3));
});

await test('a year that does not come is no lost signal', async () => {
  await go('/');
  await page.route('**/api/eaten*', (route) => route.abort());
  await go(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.getByText(/Starší jídla se teď nepodařilo načíst, zkouší se to dál\./).waitFor();
  assert.equal(await page.getByText('Bez signálu.').count(), 0);
  await reads('škvrňátka', /hodnoty k/);
  await page.unroute('**/api/eaten*');
});

await test('its food opens in a new meal', async () => {
  await go(`/znovu/${day()}/hledat`);
  await field.fill('skvrnatka');
  await page.locator('a.again', { hasText: 'škvrňátka' }).click();
  await page.waitForURL(/novy/);
  await until(async () => assert.ok((await page.locator('main input').evaluateAll((all) => all.map(({ value }) => value))).includes('škvrňátka')));
});

await end();
