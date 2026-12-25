// The own foods and the remembered corrections are looked through by name, as soon as there are many.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, api, addPhotoEntry, analysed, go, goAnew, button, settled } = await start();

const field = page.locator('#food-search');
const said = page.locator('main [role="status"]');
const foods = page.locator('a.again strong');
const corrections = page.locator('div.again strong');
const heading = page.getByRole('heading', { name: 'Zapamatované opravy' });
const names = async (rows) => (await rows.allInnerTexts()).map((name) => name.replace(/\u00a0/g, ' '));
const addFood = (name) => api('POST', '/foods', { name, per_100: { kcal: 90, protein: 10, carbs: 3, fat: 5 } });

/** Something that was estimated and that the person knows better. */
const estimate = await analysed((await addPhotoEntry({ note: 'x', date: day(), time: '00:02' })).id);
await api('PUT', `/entries/${estimate.id}`, {
  revision: estimate.revision, date: estimate.date, time: estimate.time, meal: estimate.meal, title: estimate.title, flags: estimate.flags ?? [],
  items: estimate.items.map((item) => ({ ...item, fat: item.fat + 5, fat_high: item.fat_high + 5, kcal: item.kcal + 45 })),
});
const remembered = (await api('GET', '/corrections')).map(({ name }) => name);
assert.ok(remembered.length > 0 && remembered.length < 7, `${remembered}`);
const few = ['Tvaroh Hrudka', 'Žitný chléb', 'Mandlové máslo', 'Kefír Bublina', 'Ovesný nápoj', 'Sušenky Drobek', 'Rybí salát', 'Paštika Lesní'].slice(remembered.length);
for (const name of few) await addFood(name);

await test('what is seen at a glance needs no search', async () => {
  await go('/potraviny');
  await foods.first().waitFor();
  assert.equal(await foods.count() + await corrections.count(), 8);
  assert.equal(await field.count(), 0);
});

await test('among more of them it finds foods and corrections, without accents and with any ending', async () => {
  await addFood('Švestkový koláč');
  await goAnew('/potraviny');
  await field.fill('svestkovym kolacem');
  assert.deepEqual(await names(foods), ['Švestkový koláč']);
  assert.equal(await said.innerText(), 'Nalezeno: 1');
  assert.equal(await heading.isVisible(), false, 'no heading over nothing');

  await field.fill(remembered[0].normalize('NFD').replace(/\p{M}/gu, '').toUpperCase());
  assert.ok((await names(corrections)).includes(remembered[0]));
  assert.equal(await foods.count(), 0);
  assert.equal(await heading.isVisible(), true);
});

await test('nothing found is said, and everything comes back', async () => {
  await field.fill('xyz');
  assert.equal(await said.innerText(), 'Nic takového tu není.');
  assert.equal(await foods.count() + await corrections.count(), 0);
  assert.equal(await page.getByText('Zatím žádná').isVisible(), false, 'there are some');
  await field.fill('');
  assert.equal(await said.innerText(), '');
  assert.equal(await foods.count() + await corrections.count(), 9);
});

await test('a correction is forgotten among those that were found, and the others stay hidden', async () => {
  await field.fill(remembered[0]);
  const before = (await names(corrections)).length;
  await button(`Zapomenout: ${remembered[0]}`).click();
  await until(async () => assert.equal(await corrections.count(), before - 1));
  assert.equal(await foods.count(), 0);
  await until(async () => assert.equal(await said.innerText(), before > 1 ? `Nalezeno: ${before - 1}` : 'Nic takového tu není.'));
  assert.equal((await api('GET', '/corrections')).length, remembered.length - 1);
});

await test('320 px and text of 200 %: nothing sticks out', async () => {
  const before = page.viewportSize();
  await addFood('Nejnevypočitatelnější šlehačkovník');
  await page.setViewportSize({ width: 320, height: 568 });
  await goAnew('/potraviny');
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  await field.fill('slehackovnik');
  await settled();
  assert.equal(await foods.count(), 1);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth), 320);
  assert.equal(await page.getByRole('searchbox', { name: 'Hledat potravinu' }).count(), 1);
  await page.setViewportSize(before);
});

await end();
