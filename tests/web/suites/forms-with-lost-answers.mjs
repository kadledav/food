// Every form saved with a lost answer, then saved again: done once, and nothing typed is lost.

import assert from 'node:assert/strict';

import { day, untilTrue } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const { browser, page, network, test, end, api, entries, settled, fresh, button } = await start({
  serviceWorkers: 'allow',
  beforeEach: 'startOver',
});

const EAT = /\/eat$/;
const ENTRY = /^\/api\/entries\/\d+/;
const COPY = /^\/api\/entries\/\d+\/copy$/;
const ENTRIES = /^\/api\/entries$/;
const PROFILE = /^\/api\/profile$/;
const FOODS = /^\/api\/foods/;
const MEALS_ = /^\/api\/meals/;
const USERS = /^\/api\/users/;
const saveBtn = () => button('Uložit', { exact: true });
/** Until an error like that stands somewhere on the page. */
const err = (pattern) =>
  untilTrue(async () =>
    (await page.locator('.error').allInnerTexts()).some((said) => pattern.test(said.replace(/\u00a0/g, ' '))),
  );

const openEntry = async (id) => {
  await page.goto(network.url + '/#/x');
  await page.goto(network.url + `/#/zaznam/${day()}/${id}`);
  await page.getByRole('heading', { name: 'Příště bez focení' }).waitFor();
};

const mk = async () => {
  const e = await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: '12:10',
    meal: 'lunch',
    title: 'Kuře s rýží',
    flags: ['fried'],
    items: [item('kuře', 150, 200, 40, 0, 3.3, 6.1), item('rýže', 180, 235, 5, 50, 1, 2)],
  });
  await openEntry(e.id);
  return e;
};

await test('entry editor: lost, then saved', async () => {
  const e = await mk();
  await page.goto(network.url + `/#/zaznam/${day()}/${e.id}/upravit`);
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

await test('food: new, lost, reload, the same again', async () => {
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
});

await test('food: a name that is taken is still said', async () => {
  await newFood('Jogurt', '9');
  await saveBtn().click();
  await err(/už máš/);
  await page.reload();
});

await test('food: change, lost, then saved; changed elsewhere', async () => {
  const [f] = await foods('Jogurt');
  await page.goto(network.url + '/#/potraviny/' + f.id);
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
  await saveBtn().count();
});

await test('own meal: lost, sheet closed, another name: one meal', async () => {
  await mk();
  const keep = async (n) => {
    await button('Mezi moje jídla').click();
    await page.locator('#own-title').fill(n);
    await page.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
  };
  network.rule('POST', MEALS_, 'lose', 9);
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
  network.rule('POST', MEALS_, 'lose', 9);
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
});

await test('own meal: change, lost, then saved; changed elsewhere', async () => {
  const [m] = await api('GET', '/meals');
  await fresh();
  await page.goto(network.url + '/#/znovu');
  await settled();
  await page.goto(network.url + '/#/moje/' + m.id);
  await settled();
  await page.getByLabel('Název jídla').fill('Oběd D');
  network.rule('PUT', MEALS_, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await saveBtn().click();
  await page.waitForURL(/znovu$/);
  assert.equal((await api('GET', '/meals')).find((x) => x.id === m.id).title, 'Oběd D');
});

await test('account: lost, then there once and with the new password', async () => {
  await page.goto(network.url + '/#/ucty');
  await button('Přidat účet').first().click();
  await page.locator('#account-name').fill('petra');
  await page.locator('#account-password').fill('zkusebni-heslo-7');
  network.rule('POST', USERS, 'lose', 9);
  const add = () => page.locator('dialog').getByRole('button', { name: 'Přidat účet' }).click();
  await add();
  await err(/neodpovídá/);
  network.clear();
  await page.locator('#account-password').fill('zkusebni-heslo-8');
  await add();
  await page.getByText('Účet petra je založený.').waitFor();
  assert.equal((await api('GET', '/users')).length, 2);
  const o = await browser.newContext();
  const r = await o.request.post('http://127.0.0.1:8186/api/login', { data: { name: 'petra', password: 'zkusebni-heslo-8' } });
  assert.equal(r.status(), 204);
  network.rule('PUT', USERS, 'lose', 9);
  await button('Zablokovat').click();
  await page.locator('dialog').getByRole('button', { name: 'Zablokovat' }).click();
  await page
    .getByText(/Server neodpovídá/)
    .first()
    .waitFor();
  network.clear();
  await button('Zablokovat').click();
  await page.locator('dialog').getByRole('button', { name: 'Zablokovat' }).click();
  await page.getByText('Účet petra je zablokovaný.').waitFor();
  await o.close();
});

await end();
