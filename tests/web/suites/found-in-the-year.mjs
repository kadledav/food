// Food that was eaten long ago and is found by its name, not offered by itself.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addMeal, addPhotoEntry, go, goAnew, leaveBy, button, dialogButton, settled } = await start();

const field = page.locator('#again-search');
const meals = page.locator('.again-list').first().locator('li');
/** How many times the whole year was sent, and how many times it was only the same as before. */
const sent = { all: 0, same: 0 };
page.on('response', (response) => { if (/\/api\/eaten(\?|$)/.test(response.url())) sent[response.status() === 204 ? 'same' : 'all'] += 1; });
const plainText = (text) => text.replace(/\u00a0/g, ' ');
const row = (name) => page.locator('.again-list li', { has: page.getByText(name, { exact: true }) });
const reads = (name, words) => until(async () => assert.match(plainText(await row(name).innerText()), words));
/** In the bar, where it moves nothing. */
const says = (words) => until(async () => assert.match(plainText(await page.locator('.bar > .standing').innerText()), words));
const look = async (text) => { await go('/'); await go(`/again/${day()}/search`); await field.fill(text); };
/** Written with the same day and time, as a correction from elsewhere does it. */
const correct = (entry, fat, flags, others = {}) => api('PUT', `/entries/${entry.id}`, {
  revision: entry.revision, date: entry.date, time: entry.time, meal: entry.meal, title: entry.title, flags,
  items: entry.items.map(({ name, grams, kcal, protein, carbs, fiber }) => ({ name, grams, kcal, protein, carbs, fiber, fat, ...others })),
});
const valuesOnPage = () => page.locator('main input').evaluateAll((all) => all.map(({ value }) => value));
const writtenToday = async (title) => (await api('GET', `/days/${day()}`)).entries.find((entry) => entry.title === title);
const found = async () => (await page.locator('.again-list strong').allInnerTexts()).map((title) => title.replace(/\u00a0/g, ' '));

await addPhotoEntry({ hue: 30, title: 'Škvrňátka na smetaně', date: day(-300), time: '12:00', meal: 'lunch', items: [item('škvrňátka', 400, 700, 35, 60, 28)] });
await addMeal('skvrnatka na smetane', 21, 'lunch', { date: day(-200) });
const cake = await addMeal('Makový hrbolák', 14, 'afternoon_snack', { date: day(-150), items: [item('makový hrbolák', 120, 380, 7, 48, 14)] });
await addMeal('Rajská polévka', 4);

await test('the list has only what is eaten lately, typing finds the whole year', async () => {
  await go(`/again/${day()}`);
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
  await go(`/again/${day()}/search`);
  await settled();
  assert.deepEqual([sent.all, sent.same > 0], [1, true], 'nothing has changed');
});

await test('one tap writes it today', async () => {
  await go(`/again/${day()}/search`);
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
  await goAnew(`/again/${day()}/search`);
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
  await go(`/again/${day()}/search`);
  await field.fill('skvrnatka');
  await says(/Hledá se jen v tom, co telefon zná k \d+\. \d+\. Vybrané/);
  assert.deepEqual(await found(), ['skvrnatka na smetane', 'škvrňátka']);
  network.down = false;
});

await test('what was deleted is not found on the next visit', async () => {
  for (const { id, title } of (await api('GET', `/days/${day()}`)).entries) if (title === 'Makový hrbolák') await api('DELETE', `/entries/${id}`);
  await api('DELETE', `/entries/${cake.id}`);
  await go('/');
  await go(`/again/${day()}/search`);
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
  await go(`/new-entry/${day()}`);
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
  await go(`/again/${day()}/search`);
  await field.fill('hrabetina');
  await reads('Hrabětina', /4 g tuku, 100 kcal$/);
  await says(/Hledám i ve starších jídlech… Zatím je tu to, co telefon zná k \d+\. \d+\.$/);
  await page.locator('a.again', { hasText: 'hrabětina' }).click();
  await until(async () => assert.ok((await valuesOnPage()).includes('30')));
  assert.equal(held.hits, 1);
  await button('Uložit').click();
  await until(async () => {
    const { flags, items } = await writtenToday('hrabětina');
    assert.deepEqual([flags, items[0].fat], [['fried'], 30]);
  });
});

const sheetText = () => page.locator('dialog.sheet').innerText().then(plainText);
const input = (name) => page.locator(`main input[id^=${name}]`).first();
const save = () => button('Uložit', { exact: true });
/** Opens the found food without a signal. Before the screen says so, its list may be drawn anew right under the finger. */
async function openAsKnown(name) {
  await says(/Hledá se jen v tom, co telefon zná k/);
  await page.locator('a.again', { hasText: name }).click();
  await page.getByText(new RegExp(`Hodnoty pro „${name}“ zná telefon k\\s\\d+\\.\\s\\d+\\., novější se teď nepodařilo načíst\\.`)).waitFor();
}
/** The phone knows it with 3 g, the diary has `change` now, and it was opened without a signal, which is back. */
async function openOld(name, change = (entry) => correct(entry, 31, ['fried'])) {
  const entry = await addMeal(name[0].toUpperCase() + name.slice(1), 3, 'lunch', { date: day(-190), items: [item(name, 100, 100, 5, 10, 3)] });
  await look(name);
  await reads(name, /3 g tuku$/);
  await change(entry);
  network.down = true;
  await look(name);
  await openAsKnown(name);
  assert.ok((await valuesOnPage()).includes('3'));
  network.down = false;
}
const isAsked = () => page.getByRole('heading', { name: /V\sdeníku jsou jiné hodnoty/ }).waitFor();
const stored = (name, expected) => until(async () => {
  const { flags, items } = (await api('GET', `/days/${day()}`)).entries.find((entry) => entry.items.some((one) => one.name === name));
  assert.deepEqual([flags, items[0].grams, items[0].fat], expected);
});

for (const [what, address, ago] of [['the year', 'eaten', 180], ['the short list', 'recent', 2]]) {
  await test(`an answer that comes later than a newer one does not take away what is in the list: ${what}`, async () => {
    const name = `rakytník ${address}`;
    const pattern = new RegExp(`/api/${address}(\\?|$)`);
    // It has to be another one than the phone has, so that the server sends it whole.
    await addMeal(`Před: ${what}`, 5, 'lunch', { date: day(-ago) });
    await go('/');
    // What is in both would be found in the other one.
    if (address === 'recent') network.rule('GET', /\/api\/eaten(\?|$)/, 'cut', Infinity);
    const slow = network.rule('GET', pattern, 'slow', 1, 2500);
    const asked = page.waitForRequest((request) => pattern.test(request.url()));
    await go(`/again/${day()}/search`);
    const old = (await asked).response();
    await until(() => assert.equal(slow.hits, 1));
    await addMeal('Rakytník', 3, 'lunch', { date: day(-ago), items: [item(name, 100, 100, 5, 10, 3)] });
    await look(name);
    await reads(name, /3 g tuku$/);
    network.down = true;
    await look(name);
    await (await old).finished();
    await settled();
    await openAsKnown(name);
    network.down = false;
    await leaveBy(save());
  });
}

const addOwn = (title, fat) => api('POST', '/meals', { key: newKey(), title, portions: 1, flags: [], cooked_grams: null, unknown: [], items: [item('kdoule', 300, 400, 5, 60, fat)] });

await test('an own meal corrected here does not go back to what was asked for before that', async () => {
  const { id } = await addOwn('Kdoulový nákyp', 3);
  await go('/x');
  const slow = network.rule('GET', /\/api\/meals$/, 'slow', 1, 3500);
  const asked = page.waitForRequest((request) => /\/api\/meals$/.test(request.url()));
  // The day asks for it and nothing on it waits for that.
  await page.goto(`${network.url}/#/`);
  const old = (await asked).response();
  await until(() => assert.equal(slow.hits, 1));
  await settled();
  // Nothing newer comes, so from now on the app knows only what the phone has.
  network.rule('GET', /\/api\/recent$/, 'cut', Infinity);
  await go(`/meals/${id}`);
  await button('Hodnoty').click();
  await page.getByLabel('Tuky (g)').fill('30');
  await leaveBy(save());
  await (await old).finished();
  await settled();
  await field.fill('kdoulovy');
  await reads('Kdoulový nákyp', /30 g tuku/);
  await field.fill('kdoulovy nakyp');
  await reads('Kdoulový nákyp', /30 g tuku/);
  network.clear();
  await go('/');
  await go(`/again/${day()}`);
  await field.fill('kdoulovy');
  await reads('Kdoulový nákyp', /30 g tuku/);
});

/** Nothing newer comes to the list, so the app knows only what the phone has. */
const keepAsKnown = () => network.rule('GET', /\/api\/recent$/, 'cut', Infinity);

await test('an own food corrected or deleted among the own foods is offered so at once', async () => {
  const { id } = await api('POST', '/foods', { name: 'Pomazánka Brumla', per_100: { kcal: 90, protein: 2, carbs: 6, fat: 5 } });
  await look('brumla');
  await reads('Pomazánka Brumla', /90 kcal ve 100 g/);
  keepAsKnown();
  await go(`/foods/${id}`);
  await page.getByLabel('Název').fill('Pomazánka Brumla s pažitkou');
  await page.getByLabel('Tuky (g)').fill('31');
  await page.getByLabel('Energie (kcal)').fill('310');
  await leaveBy(save());
  await go(`/again/${day()}/search`);
  await field.fill('brumla');
  await reads('Pomazánka Brumla s pažitkou', /310 kcal ve 100 g/);
  assert.equal(await row('Pomazánka Brumla').count(), 0);
  const fat = await page.evaluate(async (id) => (await import('/js/repertoire.js')).ownFoods().find((food) => food.id === id).per_100.fat_high, id);
  assert.equal(fat, 31);
  await go(`/foods/${id}`);
  await button('Smazat potravinu').click();
  await dialogButton('Smazat').click();
  await page.getByText('Potravina je smazaná.').waitFor();
  await go(`/again/${day()}/search`);
  await field.fill('brumla');
  await page.getByText('Nic takového tu není.').waitFor();
  network.clear();
});

await test('a deleted own meal is not offered any more', async () => {
  const { id } = await addOwn('Mišpulový koláč', 3);
  await look('mispulovy');
  await reads('Mišpulový koláč', /3 g tuku/);
  keepAsKnown();
  await go(`/meals/${id}`);
  await button('Smazat z mých jídel').click();
  await dialogButton('Smazat').click();
  await page.getByText('Jídlo je smazané.').waitFor();
  await field.fill('mispulovy');
  await page.getByText('Nic takového tu není.').waitFor();
  network.clear();
});

await test('what was saved while the list was on its way is asked for again, and an older answer changes nothing', async () => {
  await go('/x');
  await addOwn('Kdoule', 1);
  const { id } = await api('POST', '/foods', { name: 'Tvaroh Kopeček', per_100: { kcal: 90, protein: 10, carbs: 3, fat: 5 } });
  const slow = network.rule('GET', /\/api\/foods$/, 'slow', 1, 1200);
  const saved = await page.evaluate(async (id) => {
    const { changeFood, forget, loadRepertoire, ownFoods } = await import('/js/repertoire.js');
    const api = await import('/js/api.js');
    // Also when nothing was known before.
    forget();
    const loading = loadRepertoire();
    await new Promise((resolve) => { setTimeout(resolve, 500); });
    const [food] = (await api.foods()).filter((one) => one.id === id);
    await changeFood(id, { revision: food.revision, name: food.name, unit: food.unit, flags: food.flags, codes: food.codes, per_100: { ...food.per_100, fat: 50 } });
    await loading;
    return ownFoods().find((one) => one.id === id)?.per_100.fat;
  }, id);
  assert.equal(slow.hits, 1);
  assert.equal(saved, 50);
  const late = network.rule('GET', /\/api\/meals$/, 'slow', 1, 1200);
  const title = await page.evaluate(async () => {
    const { changeMeal, ownMeal, readMeals } = await import('/js/repertoire.js');
    const old = readMeals();
    await new Promise((resolve) => { setTimeout(resolve, 500); });
    const [{ id, revision, portions, flags, items, unknown }] = await (await import('/js/api.js')).meals();
    await changeMeal(id, { revision, title: 'Kdoule nová', portions, flags, items, unknown });
    await old;
    return ownMeal(id).title;
  });
  assert.equal(late.hits, 1);
  assert.equal(title, 'Kdoule nová');
  await go('/');
});

await test('an old food is saved only after the person has chosen, never by a second tap', async () => {
  for (const [name, pause] of [['trnkanec', 0], ['trnkáček', 150], ['trnkovník', 400]]) {
    await openOld(name);
    const box = await save().boundingBox();
    const tap = () => page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
    await tap();
    await page.waitForTimeout(pause);
    await tap();
    await isAsked();
    assert.match(await sheetText(), new RegExp(`„${name}“ má v deníku teď 100 g, 100 kcal, 31 g tuku\\. Je v tom smažené\\.\\s+Tady je 100 g, 100 kcal, 3 g tuku\\.`));
    assert.equal(await writtenToday(name), undefined, `${pause} ms apart`);
    await button('Vzít hodnoty z deníku').click();
    await stored(name, [['fried'], 100, 31]);
  }
});

await test('who wants neither goes on writing, and may keep the own values', async () => {
  await openOld('bezinkovec', (entry) => correct(entry, 31, [], { protein: 9 }));
  await save().click();
  await isAsked();
  await button('Zrušit').click();
  await input('item-grams').fill('200');
  await save().click();
  await isAsked();
  assert.match(await sheetText(), /Tady je 200 g, 200 kcal, 6 g tuku\. Liší se bílkoviny\.\s+Hodnoty z deníku se přepočítají na tvoje množství\./);
  await button('Nechat moje').click();
  await stored('bezinkovec', [null, 200, 6]);
});

await test('another name does not hide where the values are from, not even after a reload', async () => {
  await openOld('cibulovník');
  await input('item-name').fill('cibulovník domácí');
  await input('item-grams').fill('200');
  await page.waitForTimeout(500);
  await goAnew(`/new-entry/${day()}`);
  await save().click();
  await isAsked();
  assert.equal(await writtenToday('cibulovník domácí'), undefined);
  await button('Vzít hodnoty z deníku').click();
  await stored('cibulovník domácí', [['fried'], 200, 62]);
});

await test('taken values bring their flags also after a reload', async () => {
  await openOld('mátovník');
  await page.waitForTimeout(500);
  await goAnew(`/new-entry/${day()}`);
  await save().click();
  await isAsked();
  await button('Vzít hodnoty z deníku').click();
  await stored('mátovník', [['fried'], 100, 31]);
});

const typeFat = async (fat) => {
  await page.getByRole('button', { name: 'Hodnoty' }).click();
  await input('value-fat').fill(fat);
};

await test('nobody is asked about what is as in the diary or was typed', async () => {
  await openOld('hrachovník', (entry) => correct(entry, 30, []));
  await typeFat('30');
  await save().click();
  await until(async () => assert.equal((await writtenToday('hrachovník')).items[0].fat, 30));
  await openOld('hrachovák', async () => {});
  await input('item-grams').fill('150');
  await save().click();
  await stored('hrachovák', [null, 150, 4.5]);
  await openOld('hrachovec');
  await typeFat('12');
  await input('value-kcal').fill('250');
  await button('nic z toho').click();
  await save().click();
  await stored('hrachovec', [[], 100, 12]);
});

await test('a missing warning is asked about whatever numbers were typed', async () => {
  for (const [name, energy] of [['lipovník', null], ['lipovec', '250']]) {
    await openOld(name, (entry) => correct(entry, 30, ['fried']));
    await typeFat('30');
    if (energy) await input('value-kcal').fill(energy);
    await save().click();
    await page.getByRole('heading', { name: /V\sdeníku je to jinak označené/ }).waitFor();
    assert.match(await sheetText(), new RegExp(`U „${name}“ je v deníku teď: je v tom smažené\\.\\s+Množství a hodnoty zůstanou, jak jsou tady\\.`));
    assert.equal(await writtenToday(name), undefined);
    await button('Označit stejně').click();
    await stored(name, [['fried'], 100, 30]);
    assert.equal((await writtenToday(name)).items[0].kcal, Number(energy ?? 100));
  }
});

const openSheets = () => page.locator('dialog[open]');
const isLeaving = () => page.getByRole('heading', { name: 'Odejít bez uložení?' }).waitFor();
const back = () => page.locator('.form-bar a', { hasText: 'Zpět' });

await test('one question at a time: another sheet ends the saving', async () => {
  await openOld('javorník');
  const slow = () => network.rule('GET', /\/api\/eaten\/item/, 'slow', 1, 1200);
  const stays = async () => {
    await page.waitForTimeout(2000);
    assert.equal(await openSheets().count(), 1);
    assert.equal(await writtenToday('javorník'), undefined);
  };
  // While the server is asked.
  slow();
  await save().click();
  await back().click();
  await isLeaving();
  await stays();
  await button('Zůstat').click();
  slow();
  await save().click();
  await button('Přidat položku').click();
  await page.locator('#add-search').waitFor();
  await stays();
  await page.keyboard.press('Escape');
  // While the person is asked.
  await save().click();
  await isAsked();
  await page.goBack();
  await isLeaving();
  await stays();
  await button('Zůstat').click();
  assert.equal(await openSheets().count(), 0);
  await save().click();
  await isAsked();
  await button('Vzít hodnoty z deníku').click();
  await stored('javorník', [['fried'], 100, 31]);
});

await test('a check that fails for long is no dead end', async () => {
  for (const status of [500, 404]) {
    const name = `habrovník ${status === 500 ? 'malý' : 'velký'}`;
    await openOld(name);
    await page.route('**/api/eaten/item*', (route) => route.fulfill({ status, contentType: 'application/json', body: '{"message":"Chyba."}' }));
    const isUnsure = async () => {
      await page.getByRole('heading', { name: 'Nejde ověřit, jestli to platí' }).waitFor();
      assert.match(await sheetText(), new RegExp(`Hodnoty pro „${name}“ jsou z telefonu, k \\d+\\. \\d+\\., a deník teď neodpověděl, jestli se mezitím nezměnily\\.\\s+Tady je 100 g, 100 kcal, 3 g tuku\\.`));
    };
    await save().click();
    await isUnsure();
    await button('Zkusit znovu').click();
    await isUnsure();
    assert.equal(await writtenToday(name), undefined);
    if (status === 500) {
      await button('Nechat moje').click();
      await stored(name, [null, 100, 3]);
      await page.unroute('**/api/eaten/item*');
    } else {
      await page.unroute('**/api/eaten/item*');
      await button('Zkusit znovu').click();
      await isAsked();
      await button('Vzít hodnoty z deníku').click();
      await stored(name, [['fried'], 100, 31]);
    }
  }
});

await test('a food whose check fails opens as the phone knows it', async () => {
  await addMeal('Olšovník', 3, 'lunch', { date: day(-190), items: [item('olšovník', 100, 100, 5, 10, 3)] });
  await look('olsovnik');
  await reads('olšovník', /3 g tuku$/);
  await page.route('**/api/eaten/item*', (route) => route.fulfill({ status: 404, contentType: 'application/json', body: '{"message":"Chyba."}' }));
  await page.locator('a.again', { hasText: 'olšovník' }).click();
  await page.getByText(/Hodnoty pro „olšovník“ zná telefon k/).waitFor();
  await page.unroute('**/api/eaten/item*');
  await save().click();
  await stored('olšovník', [null, 100, 3]);
});

await test('the short list says from when it is when the server is slow', async () => {
  const entry = await addMeal('Fazolník', 3, 'lunch', { date: day(-5), items: [item('fazolník', 100, 100, 5, 10, 3)] });
  await look('fazolnik');
  await reads('Fazolník', /3 g tuku, 100 kcal$/);
  await go('/');
  await correct(entry, 30, ['fried']);
  network.rule('GET', /\/api\/recent/, 'slow', 1, 2500);
  await go(`/again/${day()}/search`);
  await field.fill('fazolnik');
  await says(/^Čeká se na server\. Zatím je tu to, co telefon zná k \d+\. \d+\.$/);
  await reads('Fazolník', /\n3 g tuku, 100 kcal$/);
  await reads('Fazolník', /30 g tuku[^]*100 kcal$/);
});

await test('a year that does not come is no lost signal', async () => {
  await go('/');
  await page.route('**/api/eaten*', (route) => route.abort());
  await go(`/again/${day()}/search`);
  await field.fill('skvrnatka');
  await says(/^Starší jídla se teď nepodařilo načíst, zkouší se to dál\. Zatím se hledá v tom, co telefon zná k \d+\. \d+\.$/);
  assert.equal(await page.getByText('Bez signálu.').count(), 0);
  await reads('škvrňátka', /28 g tuku$/);
  await page.unroute('**/api/eaten*');
});

/** Goes to the address and watches, in each frame, where the `rows` are until the bar says `words`: {names, tops}, a list of tops for each row. */
const watched = async (address, rows, words, type = null) => {
  await page.goto(`${network.url}/#${address}`);
  if (type) await field.fill(type);
  await page.locator(rows).first().waitFor();
  return page.evaluate(async ([rows, words]) => {
    const tops = new Map();
    const said = () => [...document.querySelectorAll('#screen *')].some((one) => one.childElementCount === 0 && one.textContent.includes(words));
    for (let after = 0; after < 10; after += said() ? 1 : 0) {
      for (const row of document.querySelectorAll(rows)) {
        const name = row.textContent.replace(/hodnoty k.*/, '');
        tops.set(name, (tops.get(name) ?? new Set()).add(Math.round(row.getBoundingClientRect().top)));
      }
      await new Promise((resolve) => { requestAnimationFrame(resolve); });
    }
    return [...tops.values()].map((all) => [...all]);
  }, [rows, words]);
};
/** The answers do not come and nobody knows it sooner than after a while. */
const loseSignalIn = (ms) => network.rule('GET', /\/api\//, 'late', Infinity, ms);

await test('that there is no signal is said without moving anything that can be tapped', async () => {
  await addMeal('Jeřabiny', 5);
  await look('skvrn');
  await reads('škvrňátka', /28 g tuku$/);
  for (const address of [`/again/${day()}`, '/']) await go(address);
  await settled();
  for (const [address, rows, type] of [
    [`/again/${day()}`, '.again-list .again', null],
    [`/again/${day()}/search`, '.again-list .again', 'skvrn'],
    ['/', '.meals a, .strip button', null],
  ]) {
    await go('/x');
    loseSignalIn(900);
    const tops = await watched(address, rows, 'Bez signálu', type);
    assert.ok(tops.length > 0, address);
    for (const one of tops) assert.equal(one.length, 1, `${address}: ${one}`);
    network.clear();
  }
});

/** The keyboard covers so much of the page; 0 puts it away. */
const coverBy = (height) => page.evaluate(async (covered) => {
  Object.defineProperty(visualViewport, 'height', { configurable: true, get: () => innerHeight - covered });
  visualViewport.dispatchEvent(new Event('resize'));
  await new Promise((resolve) => { setTimeout(resolve, 300); });
}, height);

/** Large text in the bar gets smaller one frame after its words came, see `covering` in viewport.js, and the bar is measured again after that. */
const barIsMeasured = () => page.evaluate(async () => {
  for (let frame = 0; frame < 4; frame++) await new Promise((resolve) => { requestAnimationFrame(resolve); });
});

await test('while somebody types it is said above the keyboard, and moves nothing', async () => {
  for (const [width, height, keyboard, size] of [[402, 874, 336, 100], [320, 568, 253, 100], [320, 568, 253, 200]]) {
    const where = `${width} px, ${size} %`;
    await page.setViewportSize({ width, height });
    await goAnew(`/again/${day()}/search`);
    await page.evaluate((percent) => { document.documentElement.style.fontSize = `${percent}%`; }, size);
    await field.fill('skvrn');
    await reads('škvrňátka', /28 g tuku$/);
    await settled();
    await field.tap();
    await coverBy(keyboard);
    const tops = () => page.locator('#again-search, .again-list .again').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().top));
    const before = await tops();
    network.rule('GET', /\/api\//, 'cut', Infinity);
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await says(/^Bez signálu/);
    assert.deepEqual(await tops(), before, where);
    await barIsMeasured();
    assert.deepEqual(await tops(), before, where);
    const [told, search] = [await page.locator('.bar > .standing').boundingBox(), await field.boundingBox()];
    assert.ok(told.y + told.height <= height - keyboard, `${where}: behind the keyboard`);
    assert.ok(search.y >= 0 && search.y + search.height <= told.y, `${where}: over the field`);
    await coverBy(0);
    const back = await page.locator('.bar').getByText('Zpět').boundingBox();
    assert.ok(back.y + back.height <= height && back.y > height - keyboard, `${where}: the bar is back`);
    network.clear();
  }
  await page.setViewportSize({ width: 402, height: 874 });
});

await test('a tap that has begun reaches its row, whatever comes meanwhile', async () => {
  await addMeal('Borůvky', 5);
  await look('skvrn');
  await reads('škvrňátka', /28 g tuku$/);
  await go(`/again/${day()}`);
  await go('/x');
  loseSignalIn(900);
  await page.goto(`${network.url}/#/again/${day()}/search`);
  await field.fill('skvrn');
  const chosen = page.locator('a.again', { hasText: 'škvrňátka' });
  await chosen.hover();
  await page.mouse.down();
  await page.waitForTimeout(1300);
  assert.doesNotMatch(await page.locator('.bar').innerText(), /Bez signálu/, 'the finger is still there');
  await page.mouse.up();
  await page.getByText(/Hodnoty pro „škvrňátka“ zná telefon/).waitFor();
  network.clear();
  await leaveBy(save());

  // A newer list has one more row above it.
  await go('/x');
  await addMeal('Aronie s jogurtem', 2, 'lunch', { date: day(-3) });
  const slow = network.rule('GET', /\/api\/recent$/, 'slow', 1, 900);
  await page.goto(`${network.url}/#/again/${day()}`);
  const meal = page.locator('button.again', { hasText: 'Borůvky' });
  await meal.hover();
  await page.mouse.down();
  await until(() => assert.equal(slow.hits, 1));
  await page.waitForTimeout(1200);
  const before = (await api('GET', `/days/${day()}`)).entries.length;
  await page.mouse.up();
  await until(async () => assert.equal((await api('GET', `/days/${day()}`)).entries.length, before + 1));
  assert.equal((await api('GET', `/days/${day()}`)).entries.filter(({ title }) => title === 'Borůvky').length, 2);
  await settled();
});

await test('a finger whose end nobody tells does not stop the screen', async () => {
  await go(`/again/${day()}`);
  await page.evaluate(() => document.querySelector('h1').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })));
  network.down = true;
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await says(/^Bez signálu\. Je tu jen to, co telefon zná k \d+\. \d+\. Vybrané/);
  network.down = false;
});

await test('its food opens in a new meal', async () => {
  await go(`/again/${day()}/search`);
  await field.fill('skvrnatka');
  await page.locator('a.again', { hasText: 'škvrňátka' }).click();
  await page.waitForURL(/new-entry/);
  await until(async () => assert.ok((await page.locator('main input').evaluateAll((all) => all.map(({ value }) => value))).includes('škvrňátka')));
});

await end();
