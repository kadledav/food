// Leftovers for tomorrow and portions on a bad network.

import assert from 'node:assert/strict';

import { openLunch } from '../lib/diary.mjs';
import { day, untilTrue } from '../lib/time.mjs';
import { newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, entries, addEntry, settled, button, reads, openEntry } = await start({
  serviceWorkers: 'allow',
  beforeEach: 'startOver',
});

const ENTRY = /^\/api\/entries\/\d+/;
const COPY = /^\/api\/entries\/\d+\/copy$/;

const mk = () => openLunch({ addEntry, openEntry });

const counts = async () => (await Promise.all([-2, -1, 1].map(async (d) => (await entries(d)).length))).join();

const tomorrow = async (name) => {
  await button('Zbylo na zítra').click();
  await page.locator('dialog').getByRole('button', { name, exact: true }).click();
};

await test('tomorrow: half, lost answers of the copy and of the portion', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 1);
  network.rule('PUT', ENTRY, 'lose', 1);
  await tomorrow('půlka porce');
  await reads(/Zapsáno na zítřek/, '.copied', 30000);
  const [x, ...more] = await entries(1);
  assert.equal(more.length, 0);
  assert.equal(x.portion, 0.5);
  assert.equal(x.totals.fat_high, 4.1);
  await button('Zbylo na zítra').click();
  await page.getByText('Na zítřek už to zapsané je.').waitFor();
  await page.reload();
  await reads(/Zapsáno na zítřek/, '.copied');
  await button('Vrátit').click();
  await untilTrue(async () => (await counts()) === '0,0,0');
});

await test('tomorrow: half is never the whole', async () => {
  await mk();
  network.rule('PUT', ENTRY, 'cut', 99);
  network.rule('POST', /^\/api\/entries$/, 'lose', 2);
  await tomorrow('půlka porce');
  await reads(/Zapsáno na zítřek/, '.copied', 30000);
  const x = await entries(1);
  assert.equal(x.length, 1);
  assert.equal(x[0].portion, 0.5);
  assert.equal(x[0].totals.fat_high, 4.1);
});

await test('portion: a lost answer, then the same tap', async () => {
  const e = await mk();
  network.rule('PUT', ENTRY, 'lose', 9);
  await button('půlka porce').click();
  await page
    .getByText(/Server neodpovídá|nedorazila/)
    .first()
    .waitFor();
  network.clear();
  await button('půlka porce')
    .click()
    .catch(() => {});
  await untilTrue(async () => (await button('půlka porce').getAttribute('aria-pressed')) === 'true');
  await settled();
  assert.equal(await page.getByText('mezitím změnil').count(), 0);
  assert.equal((await api('GET', '/entries/' + e.id)).totals.fat_high, 4.1);
});

await test('portion: twice as much of a product is counted from its package, also when the answer gets lost', async () => {
  const food = await api('POST', '/foods', { name: 'Tvaroh', flags: [], per_100: { kcal: 47, protein: 3.4, carbs: 4.8, fat: 1.5 } });
  const e = await addEntry(0, '00:01', 'breakfast', 'Tvaroh', [{ food_id: food.id, grams: 150 }]);
  assert.equal(e.totals.fat, 2.3);
  await openEntry(e.id);
  network.rule('PUT', ENTRY, 'lose', 9);
  // Nor can the page read how it ended.
  network.rule('GET', /^\/api\/(days|entries)/, 'cut', 99);
  await button('dvě porce').click();
  await page.getByText(/Server neodpovídá|nedorazila/).first().waitFor();
  network.clear();
  await button('dvě porce').click();
  await untilTrue(async () => (await button('dvě porce').getAttribute('aria-pressed')) === 'true');
  await settled();
  assert.equal(await page.getByText('mezitím změnil').count(), 0);
  assert.equal((await api('GET', '/entries/' + e.id)).totals.fat, 4.5);
});

await test('portion: the whole of a half that this phone did not choose, also when the answer gets lost', async () => {
  const food = await api('POST', '/foods', { name: 'Tvaroh', flags: [], per_100: { kcal: 47, protein: 3.4, carbs: 4.8, fat: 1.5 } });
  const e = await api('POST', '/entries', { key: newKey(), date: day(), time: '00:01', meal: 'breakfast', title: 'Tvaroh', portion: 0.5, items: [{ food_id: food.id, grams: 75 }] });
  assert.equal(e.totals.fat, 1.1);
  await openEntry(e.id);
  network.rule('PUT', ENTRY, 'lose', 9);
  network.rule('GET', /^\/api\/(days|entries)/, 'cut', 99);
  await button('celá porce').click();
  await page.getByText(/Server neodpovídá|nedorazila/).first().waitFor();
  network.clear();
  await button('celá porce').click();
  await untilTrue(async () => (await button('celá porce').getAttribute('aria-pressed')) === 'true');
  await settled();
  assert.equal(await page.getByText(/změnil[ao] jinde|mezitím změnil/).count(), 0);
  // Twice the half would be 2.2.
  assert.equal((await api('GET', '/entries/' + e.id)).totals.fat, 2.3);
});

await test('tomorrow: two portions of a product are counted from its package', async () => {
  const food = await api('POST', '/foods', { name: 'Tvaroh', flags: [], per_100: { kcal: 47, protein: 3.4, carbs: 4.8, fat: 1.5 } });
  const e = await addEntry(0, '00:01', 'breakfast', 'Tvaroh', [{ food_id: food.id, grams: 150 }]);
  await openEntry(e.id);
  await tomorrow('dvě porce');
  await reads(/Zapsáno na zítřek/, '.copied', 30000);
  const [copy] = await entries(1);
  assert.deepEqual([copy.portion, copy.totals.fat], [2, 4.5]);
});

await end();
