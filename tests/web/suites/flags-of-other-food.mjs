// "Nic z toho" is said about the food that is in the meal. What comes later, or
// becomes something else, may be fried: nothing may calm before it is said again.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, api, addEntry, entries, go, goAnew, button, settled } = await start({ beforeEach: 'startOver' });

const field = page.locator('#add-search');
const none = button('nic z toho');
const names = page.getByLabel('Název', { exact: true });
const isSaid = (said) => until(async () => assert.equal(await none.getAttribute('aria-pressed'), String(said)));

const blank = async (name, energy, fat) => {
  await button('Nová položka').click();
  await page.locator('dialog').waitFor({ state: 'detached' });
  if (name) await names.last().fill(name);
  await page.getByLabel('Energie (kcal)').last().fill(energy);
  await page.getByLabel('Tuky (g)').last().fill(fat);
};
/** A meal of one food about which everything is said, and the sheet for the next one. */
const begin = async () => {
  await goAnew(`/new-entry/${day()}`);
  await blank('Suchar', '40', '1');
  await none.click();
  await isSaid(true);
  await button('Přidat položku').click();
};
const offer = async (text, name) => {
  await field.fill(text);
  await page.locator('.offer', { hasText: name }).first().click();
  await page.locator('dialog').waitFor({ state: 'detached' });
};
const saved = async () => {
  await button('Uložit').click();
  await page.locator('.left-amount').waitFor();
  await settled();
  const { flags, verdict } = (await entries()).find(({ title }) => title !== 'Řízek');
  return [flags, verdict.level];
};
const OPEN = [null, 'careful'];

await test('an own food that nobody has said it about', async () => {
  await api('POST', '/foods', { name: 'Domácí salát', per_100: { kcal: 90, protein: 5, carbs: 3, fat: 2 } });
  await begin();
  await offer('domaci', 'Domácí salát');
  await isSaid(false);
  assert.deepEqual(await saved(), OPEN);
});

await test('an own food of which it is known, and a basic one', async () => {
  await api('POST', '/foods', { name: 'Domácí salát', flags: [], per_100: { kcal: 90, protein: 5, carbs: 3, fat: 2 } });
  await begin();
  await offer('domaci', 'Domácí salát');
  await button('Přidat položku').click();
  await offer('rohlík', 'Rohlík');
  await isSaid(true);
  assert.deepEqual(await saved(), [[], 'ok']);
});

await test('a food that was eaten before', async () => {
  await addEntry(-1, '12:00', 'lunch', 'Řízek', [{ name: 'Řízek z hospody', grams: 150, kcal: 300, protein: 20, carbs: 10, fat: 6, fat_high: 9, fiber: 1 }], null);
  await begin();
  await offer('rizek z', 'Řízek z hospody');
  await isSaid(false);
  assert.deepEqual(await saved(), OPEN);
});

await test('a new item, about which it can be said then', async () => {
  await begin();
  await field.fill('klobasa');
  await blank(null, '200', '5');
  await isSaid(false);
  await none.click();
  assert.deepEqual(await saved(), [[], 'ok']);
});

await test('an item with another name', async () => {
  await goAnew(`/new-entry/${day()}`);
  await blank('Suchar', '40', '1');
  await none.click();
  await names.fill('Klobása');
  await isSaid(false);
  assert.deepEqual(await saved(), OPEN);
});

await test('an item of a stored meal with another name', async () => {
  await addEntry(0, '10:00', 'breakfast', 'Suchar', [{ name: 'Suchar', grams: 10, kcal: 40, protein: 1, carbs: 7, fat: 1, fat_high: 1, fiber: 0 }], []);
  const [{ id }] = await entries();
  await go(`/entries/${day()}/${id}/edit`);
  await isSaid(true);
  await page.getByLabel('Gramy').fill('20');
  await isSaid(true);
  await names.fill('Klobása');
  await isSaid(false);
  await button('Uložit').click();
  await until(async () => assert.deepEqual((await entries()).map(({ flags, items }) => [items[0].name, flags]), [['Klobása', null]]));
});

await end();
