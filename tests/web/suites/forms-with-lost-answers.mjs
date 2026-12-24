// Every form saved with a lost answer, then saved again: done once, and nothing typed is lost.

import assert from 'node:assert/strict';

import { openLunch } from '../lib/diary.mjs';
import { day, untilTrue } from '../lib/time.mjs';
import { PASSWORD, start } from '../lib/world.mjs';

const { browser, page, network, test, end, api, entries, addEntry, settled, fresh, button, dialogButton, openEntry } =
  await start({
    serviceWorkers: 'allow',
    beforeEach: 'startOver',
  });

const ENTRY = /^\/api\/entries\/\d+/;
const PROFILE = /^\/api\/profile$/;
const FOODS = /^\/api\/foods/;
const OWN_MEALS = /^\/api\/meals/;
const USERS = /^\/api\/users/;
const saveBtn = () => button('Uložit', { exact: true });
/** Until an error like that stands somewhere on the page. */
const err = (pattern) =>
  untilTrue(async () =>
    (await page.locator('.error').allInnerTexts()).some((said) => pattern.test(said.replace(/\u00a0/g, ' '))),
  );

const mk = () => openLunch({ addEntry, openEntry });

await test('entry editor: lost, then saved', async () => {
  const e = await mk();
  await page.goto(network.url + `/#/zaznam/${day()}/${e.id}/upravit`);
  await settled();
  await page.getByLabel('Název jídla').fill('Kuře  naruby');
  network.rule('PUT', ENTRY, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(new RegExp(`${e.id}$`));
  assert.equal((await api('GET', '/entries/' + e.id)).title, 'Kuře naruby');
});

await test('entry editor: changed elsewhere, typed stays, second save wins', async () => {
  const e = await mk();
  await page.goto(network.url + `/#/zaznam/${day()}/${e.id}/upravit`);
  await settled();
  await page.getByLabel('Název jídla').fill('Moje');
  await api('PUT', '/entries/' + e.id, {
    revision: e.revision,
    date: e.date,
    time: '13:00',
    meal: e.meal,
    title: 'Cizí',
    flags: e.flags,
    items: e.items,
  });
  await saveBtn().click();
  await err(/změnilo jinde/);
  assert.equal(await page.getByLabel('Název jídla').inputValue(), 'Moje');
  await saveBtn().click();
  await page.waitForURL(new RegExp(`${e.id}$`));
  const x = await api('GET', '/entries/' + e.id);
  assert.equal(x.title, 'Moje');
  assert.equal(x.time, '13:00');
});

const withFat = async (grams) => {
  const e = await mk();
  return api('POST', `/entries/${e.id}/added-fat`, { revision: e.revision, grams });
};
const editorOf = async ({ id }) => {
  // The page must not know the entry as it was before.
  await fresh();
  await page.goto(network.url + `/#/zaznam/${day()}/${id}/upravit`);
  await settled();
};

await test('entry editor: added fat changed or taken back in another window, the second save means what is here', async () => {
  for (const elsewhere of [10, null]) {
    const e = await withFat(5);
    await editorOf(e);
    await page.getByLabel('Název jídla').fill('Moje');
    await api('POST', `/entries/${e.id}/added-fat`, { revision: e.revision, grams: elsewhere });
    await saveBtn().click();
    await err(/změnilo jinde/);
    await saveBtn().click();
    await page.waitForURL(new RegExp(`${e.id}$`));
    const { title, added_fat: fat } = await api('GET', '/entries/' + e.id);
    assert.deepEqual([title, fat?.grams], ['Moje', 5], `it was ${elsewhere}`);
  }
});

await test('entry editor: an item added behind the added fat, the answer lost: nobody else changed it', async () => {
  const e = await withFat(5);
  await editorOf(e);
  await button('Přidat položku').click();
  await page.locator('#add-search').fill('jablko');
  await page.locator('.offer').first().click();
  network.rule('PUT', ENTRY, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(new RegExp(`${e.id}$`));
  const { items, revision } = await api('GET', '/entries/' + e.id);
  assert.deepEqual([items.length, items.at(-1).added, revision], [4, true, e.revision + 1]);
});

await test('entry editor: after a lost answer a small correction by hand is not taken for saved, another amount is', async () => {
  const food = await api('POST', '/foods', { name: 'Smetana', flags: [], per_100: { kcal: 130, protein: 3, carbs: 4, fat: 12 } });
  const milk = await api('POST', '/foods', { name: 'Mléko', flags: [], per_100: { kcal: 60, protein: 3.4, carbs: 4.8, fat: 3.3 } });
  const lost = async (item, change) => {
    const e = await addEntry(0, '00:01', 'breakfast', 'Kaše', [item]);
    await page.goto(network.url + `/#/zaznam/${day()}/${e.id}/upravit`);
    await settled();
    await change();
    network.rule('PUT', ENTRY, 'lose', 9);
    await saveBtn().click();
    await err(/neodpovídá/);
    network.clear();
    return e;
  };
  const fat = async ({ id }) => (await api('GET', '/entries/' + id)).totals.fat;
  // 27 g, and the answer to the first try got lost.
  let e = await lost({ food_id: food.id, grams: 225 }, () => page.getByLabel('Název jídla').fill('Jiná kaše'));
  await button('Hodnoty').click();
  await page.getByLabel('Tuky (g)').fill('27,7');
  await saveBtn().click();
  await err(/změnilo jinde/);
  assert.equal(await fat(e), 27);
  await saveBtn().click();
  await page.waitForURL(new RegExp(`${e.id}$`));
  assert.equal(await fat(e), 27.7);
  // The page has 0.7 * 12.5 = 8.8, the server knows better.
  e = await lost({ food_id: milk.id, grams: 20 }, () => page.getByLabel('Gramy').fill('250'));
  await saveBtn().click();
  await page.waitForURL(new RegExp(`${e.id}$`));
  assert.equal(await fat(e), 8.3);
});

await test('new entry: lost, changed, saved once with the change', async () => {
  await page.goto(network.url + `/#/novy/${day()}`);
  await settled();
  const dlg = page.locator('dialog');
  await dlg.waitFor();
  await dlg.getByRole('searchbox').fill('Rohlík');
  await dlg.getByRole('button', { name: 'Nová položka' }).click();
  await page.getByLabel('Energie (kcal)').fill('120');
  await page.getByLabel('Tuky (g)').fill('2');
  network.rule('POST', /^\/api\/entries$/, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await page.getByLabel('Tuky (g)').fill('5');
  await saveBtn().click();
  await page.locator('.left').waitFor();
  const x = (await entries()).filter((e) => /Rohlík/.test(e.title));
  assert.equal(x.length, 1);
  assert.equal(x[0].totals.fat, 5);
});

await test('goal: lost, then saved', async () => {
  await page.goto(network.url + '/#/cil');
  await settled();
  await page.getByText('Zhubnout', { exact: true }).click();
  await page.getByLabel('Výška (cm)').fill('170,5');
  await page.getByLabel('Rok narození').fill('1985');
  if (await page.getByLabel('Váha dnes (kg)').count()) await page.getByLabel('Váha dnes (kg)').fill('70,5');
  await page.getByText('Žena').click();
  await page.getByLabel('Pohyb').selectOption('light');
  network.rule('PUT', PROFILE, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.getByText('Na den z toho vychází').waitFor();
  assert.equal(await page.locator('.error:not(:empty)').count(), 0);
  assert.equal((await api('GET', '/profile')).profile.height_cm, 170.5);
});

await test('goal: changed elsewhere, then saved over it, the rest kept', async () => {
  await page.goto(network.url + '/#/cil');
  await settled();
  await page.getByLabel('Výška (cm)').fill('171');
  const s = await api('GET', '/profile');
  await api('PUT', '/profile', { revision: s.revision, profile: { ...s.profile, hand_cm: 18.5 } });
  await saveBtn().click();
  await err(/změnilo jinde/);
  assert.equal(await page.getByLabel('Výška (cm)').inputValue(), '171');
  await saveBtn().click();
  await page.getByText('Uloženo.').waitFor();
  const x = (await api('GET', '/profile')).profile;
  assert.equal(x.height_cm, 171);
  assert.equal(x.hand_cm, 18.5);
});

await test('settings: diet and hand, lost, then saved', async () => {
  await page.goto(network.url + '/#/nastaveni');
  await settled();
  await page.getByLabel('Na jedno jídlo (g)').fill('12,5');
  network.rule('PUT', PROFILE, 'lose', 9);
  await button('Uložit dietu').click();
  await err(/neodpovídá/);
  network.clear();
  await button('Uložit dietu').click();
  await page.getByText('Uloženo.').waitFor();
  await settled();
  await page.getByLabel('Délka ruky (cm)').fill('19');
  network.rule('PUT', PROFILE, 'lose', 9);
  await button('Uložit délku').click();
  await err(/neodpovídá/);
  network.clear();
  await button('Uložit délku').click();
  await untilTrue(async () => (await page.locator('.error').allInnerTexts()).every((x) => !x));
  const x = (await api('GET', '/profile')).profile;
  assert.equal(x.hand_cm, 19);
  assert.equal(x.diet.limits.meal, 12.5);
});

const newFood = async (n, fat) => {
  await page.goto(network.url + '/#/potraviny/nova');
  await settled();
  await page.getByLabel('Název').fill(n);
  await page.getByLabel('Energie (kcal)').fill('300,4');
  await page.getByLabel('Tuky (g)').fill(fat);
};

const foods = async (n) => (await api('GET', '/foods')).filter((f) => f.name.startsWith(n));

await test('food: new, lost, the same again', async () => {
  await newFood('Tvaroh', '3,2');
  network.rule('POST', FOODS, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(/potraviny$/);
  assert.equal((await foods('Tvaroh')).length, 1);
});

await test('food: new, lost, another name and value: still one', async () => {
  await newFood('Sýr', '10');
  network.rule('POST', FOODS, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await page.getByLabel('Název').fill('Sýr eidam');
  await page.getByLabel('Tuky (g)').fill('16');
  await saveBtn().click();
  await page.waitForURL(/potraviny$/);
  const x = await foods('Sýr');
  assert.equal(x.length, 1);
  assert.equal(x[0].name, 'Sýr eidam');
  assert.equal(x[0].per_100.fat, 16);
});

await test('food: new, lost, reload, the same again; a name that is taken; a change lost; changed elsewhere', async () => {
  await newFood('Jogurt', '3');
  network.rule('POST', FOODS, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await page.reload();
  await newFood('Jogurt', '3');
  await saveBtn().click();
  await page.waitForURL(/potraviny$/);
  assert.equal((await foods('Jogurt')).length, 1);

  await newFood('Jogurt', '9');
  await saveBtn().click();
  await err(/už máš/);
  await page.reload();

  const [f] = await foods('Jogurt');
  await page.goto(network.url + '/#/potraviny/' + f.id);
  await settled();
  await page.getByLabel('Bílkoviny (g)').fill('4,4');
  network.rule('PUT', FOODS, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(/potraviny$/);
  assert.equal((await foods('Jogurt'))[0].per_100.protein, 4.4);
  await settled();
  await page.goto(network.url + '/#/potraviny/' + f.id);
  await settled();
  await page.getByLabel('Bílkoviny (g)').fill('5');
  const [g] = await foods('Jogurt');
  await api('PUT', '/foods/' + f.id, {
    revision: g.revision,
    name: 'Jogurt',
    per_100: { ...g.per_100, carbs: 7 },
    flags: g.flags,
  });
  await saveBtn().click();
  await err(/změnilo jinde/);
  await saveBtn().click();
  await page.waitForURL(/potraviny$/);
  assert.equal((await foods('Jogurt'))[0].per_100.protein, 5);
});

await test('own meal: lost, sheet closed, another name: one meal; its change lost', async () => {
  await mk();
  const keep = async (n) => {
    await button('Mezi moje jídla').click();
    await page.locator('#own-title').fill(n);
    await dialogButton('Uložit').click();
  };
  network.rule('POST', OWN_MEALS, 'lose', 9);
  await keep('Oběd A');
  await err(/neodpovídá/);
  network.clear();
  await page.keyboard.press('Escape');
  await keep('Oběd B');
  await page.getByText('Uloženo. Příště').waitFor();
  let m = await api('GET', '/meals');
  assert.deepEqual(
    m.map((x) => x.title),
    ['Oběd B'],
  );
  await settled();
  network.rule('POST', OWN_MEALS, 'lose', 9);
  await keep('Oběd C');
  await err(/neodpovídá/);
  network.clear();
  await page.reload();
  await keep('Oběd C');
  await page.getByText('Uloženo. Příště').waitFor();
  m = await api('GET', '/meals');
  assert.deepEqual(
    m.map((x) => x.title),
    ['Oběd B', 'Oběd C'],
  );

  const [first] = await api('GET', '/meals');
  await fresh();
  await page.goto(network.url + '/#/znovu');
  await settled();
  await page.goto(network.url + '/#/moje/' + first.id);
  await settled();
  await page.getByLabel('Název jídla').fill('Oběd D');
  network.rule('PUT', OWN_MEALS, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(/znovu$/);
  assert.equal((await api('GET', '/meals')).find((x) => x.id === first.id).title, 'Oběd D');
});

await test('account: lost, then there once and with the new password', async () => {
  await page.goto(network.url + '/#/ucty');
  await settled();
  await button('Přidat účet').first().click();
  await page.locator('#account-name').fill('petra');
  await page.locator('#account-password').fill('zkusebni-heslo-7');
  network.rule('POST', USERS, 'lose', 9);
  const add = () => dialogButton('Přidat účet').click();
  await add();
  await err(/neodpovídá/);
  network.clear();
  await page.locator('#account-password').fill('zkusebni-heslo-8');
  await add();
  // Another password of an account that is there: who wants it?
  await err(/už vznikl/);
  await page.getByLabel('Tvoje heslo', { exact: true }).fill(PASSWORD);
  await add();
  await page.getByText('Účet petra je založený.').waitFor();
  assert.equal((await api('GET', '/users')).length, 2);
  const o = await browser.newContext();
  const r = await o.request.post(`${network.url}/api/login`, { data: { name: 'petra', password: 'zkusebni-heslo-8' } });
  assert.equal(r.status(), 204);
  network.rule('PUT', USERS, 'lose', 9);
  await button('Zablokovat').click();
  await dialogButton('Zablokovat').click();
  await page
    .getByText(/Server neodpovídá/)
    .first()
    .waitFor();
  network.clear();
  await button('Zablokovat').click();
  await dialogButton('Zablokovat').click();
  await page.getByText('Účet petra je zablokovaný.').waitFor();
  await o.close();
});

await end();
