// "Pestrost" in the overview: groups of food by the names of items, and at most one sentence.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, test, end, api, addEntry, changeProfile, go, button, network, onAnotherPhone } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const card = (where = page) => where.locator('.overview section').filter({ has: where.getByRole('heading', { name: 'Pestrost' }) });
/** Without the bar that stands over the card. */
const shot = async (name, where = page) => {
  if (!SHOTS) return;
  await where.locator('.bar').last().evaluate((bar) => { bar.style.visibility = 'hidden'; });
  await card(where).screenshot({ path: `${SHOTS}/${name}.png` });
};
/** It is folded until somebody wants it. */
const unfold = (where = page) => where.locator('.variety > summary').click();
const cardText = async () => (await card().innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const food = (name, grams, kcal, fat = 3) => item(name, grams, kcal, 2, 3, fat);
/** Five groups: chicken again and again, never a fish. */
const wholeDay = async (offset) => {
  await addEntry(offset, '07:30', 'breakfast', 'Rohlík se sýrem', [food('Rohlík', 90, 250), food('Eidam', 40, 110)]);
  await addEntry(offset, '12:10', 'lunch', 'Kuře s rýží', [food('Kuře s rýží', 400, 600), food('Rajče', 80, 20)]);
  await addEntry(offset, '18:30', 'dinner', 'Těstoviny s brokolicí', [food('Těstoviny s brokolicí', 300, 500), food('Jablko', 150, 80)]);
};
const openMonth = async () => {
  await go('/prehled');
  await button('Měsíc').click();
  await until(async () => assert.match(await cardText(), /./));
  await unfold();
};
const fits = (where = page) => where.evaluate(() => document.documentElement.scrollWidth <= innerWidth);

await test('few whole days say only that there will be something', async () => {
  await go('/prehled');
  assert.equal(await card().count(), 0, 'nothing is written at all');
  for (const offset of [0, -1, -2, -3, -4]) await wholeDay(offset);
  await go('/prehled');
  assert.equal(await cardText(), 'Pestrost | Ukáže se, až bude v tomhle období zapsaných aspoň 5 celých dnů.');
  await shot('malo-dnu');
});

await test('five days are counted, folded and without a sentence', async () => {
  await wholeDay(-5);
  await go('/prehled');
  assert.equal(await cardText(), 'Pestrost | 5 z 9 skupin potravin, 3 různé rostliny');
  const [above, below] = await Promise.all(['.nourishment', '.variety'].map((name) => page.locator(name).boundingBox()));
  assert.ok(above.y < below.y);
  await shot('sbaleno');
  await unfold();
  const words = await cardText();
  assert.match(words, /různé rostliny \| Skupiny a co přinášejí \| Zelenina: 5 dnů z 5 \| hlavně vitamin C a vláknina \| Ovoce: 5 dnů z 5/);
  assert.match(words, /Ryby: 0 dnů z 5 \| vitamin B12, selen, tučné i vitamin D \| Maso: 5 dnů z 5/);
  assert.match(words, /Za 5 celých zapsaných dnů bez dneška, podle názvů položek\. Je to odhad, ne hodnocení\.$/);
  assert.equal(await page.locator('.groups > li').count(), 9);
  assert.equal(await fits(), true);
});

await test('what is not in the records comes with one own meal', async () => {
  for (let offset = -14; offset < -5; offset++) await wholeDay(offset);
  await openMonth();
  assert.match(await cardText(), /3 různé rostliny \| Za 14 celých dnů není v zápisech žádná ryba\. \| Jestli byla, stačí u jídla opravit název položky\. \| Skupiny/);
  for (const offset of [-40, -41]) await addEntry(offset, '18:30', 'dinner', 'Treska s bramborem', [food('Treska', 150, 150, 6), food('Brambory', 200, 160, 0)]);
  await openMonth();
  assert.match(await cardText(), /název položky\. \| Na zkoušku: „Treska s bramborem“ má nejvýš 6 g tuku\. \| Skupiny/);
  assert.match(await cardText(), /Ryby: 0 dnů ze 14/);
  await shot('chybi-ryba-s-napadem');
});

await test('it is there without a signal', async () => {
  network.down = true;
  await page.evaluate(() => { location.hash = '#/'; });
  await page.locator('.left').waitFor();
  await page.evaluate(() => { location.hash = '#/prehled'; });
  await page.locator('.variety').waitFor();
  assert.match(await cardText(), /5 z 9 skupin potravin/);
  network.down = false;
});

await test('nothing sticks out at 320 px, also with the text twice as large, and in the dark', async () => {
  if (SHOTS) {
    await page.emulateMedia({ colorScheme: 'light' });
    await openMonth();
    await shot('402-svetle');
    await page.emulateMedia({ colorScheme: 'dark' });
    await shot('402-tmave');
    await page.emulateMedia({ colorScheme: null });
  }
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (phone) => {
    await go('/prehled', phone);
    await phone.getByRole('button', { name: 'Měsíc' }).click();
    await phone.locator('.variety').waitFor();
    await unfold(phone);
    for (const size of [100, 200]) {
      await phone.evaluate((percent) => { document.documentElement.style.fontSize = `${percent}%`; }, size);
      await until(async () => assert.equal(await fits(phone), true, `${size} %`));
      const isInside = await card(phone).evaluate((section) => [...section.querySelectorAll('*')].every((part) => part.scrollWidth <= part.clientWidth + 1 || getComputedStyle(part).display === 'inline'));
      assert.equal(isInside, true, `${size} %: a word is cut`);
      await shot(`320-${size}`, phone);
    }
  });
});

await test('after a trouble the group is never mentioned, legumes neither with the diet', async () => {
  const [fish] = (await api('GET', `/days/${day(-40)}`)).entries;
  await api('POST', `/entries/${fish.id}/trouble`, {});
  await openMonth();
  assert.match(await cardText(), /3 různé rostliny \| Kuře: k obědu nebo večeři ve 14 dnech ze 14\. \| Skupiny/);
  await shot('opakuje-se');
  const { profile: { diet } } = await api('GET', '/profile');
  await changeProfile({ diet: { ...diet, enabled: false } });
  await openMonth();
  assert.match(await cardText(), /Za 14 celých dnů nejsou v zápisech žádné luštěniny\. \| Jestli byly, stačí u jídla opravit název položky\. \| Skupiny/);
  await shot('chybi-lusteniny');
  await changeProfile({ diet });
});

await test('a varied week is praised', async () => {
  await addEntry(-1, '16:00', 'afternoon_snack', 'Jogurt s mandlemi', [food('Jogurt s mandlemi', 150, 200)]);
  await addEntry(-2, '16:00', 'afternoon_snack', 'Vejce', [food('Vejce vařené', 60, 90)]);
  await addEntry(-3, '16:00', 'afternoon_snack', 'Hummus', [food('Hummus', 60, 150)]);
  await go('/prehled');
  await unfold();
  assert.match(await cardText(), /^Pestrost \| 8 z 9 skupin potravin, 5 různých rostlin \| Jíš pestře\. V zápisech je 8 z 9 skupin potravin\. \| Skupiny/);
  await shot('pestre');
});

await test('names that tell nothing lead to no sentence', async () => {
  for (let offset = -14; offset < 0; offset++) await addEntry(offset, '20:00', 'dinner', 'Menu', [food('Menu', 400, 700)]);
  await openMonth();
  assert.match(await cardText(), /5 různých rostlin \| U části jídel není z názvu poznat, co v nich bylo\. \| Skupiny/);
  await shot('nepoznane');
});

await end();
