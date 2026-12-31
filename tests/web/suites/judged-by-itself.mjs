// A food in a meal that is over the limit already is judged by itself.

import assert from 'node:assert/strict';
import { day } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver' });
const { page, test, end, addEntry, go, text, fresh, api, addPhotoEntry } = w;
const part = (name, fat, high, kcal = 95) => item(name, 300, kcal, 10, 30, fat, high);
const row = (title) => page.locator('a.meal', { hasText: title });
const rowText = async (title) => (await row(title).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');

await test('a harmless food after a meal over the limit', async () => {
  const fried = await addEntry(0, '12:10', 'afternoon_snack', 'Smažený sýr s hranolky', [part('sýr', 62, 75, 1400)], ['fried']);
  await addEntry(0, '12:11', 'afternoon_snack', 'Jogurt', [part('jogurt', 5, 6)]);
  const soup = await addEntry(0, '12:19', 'afternoon_snack', 'Zeleninová polévka', [part('polévka', 3, 5)]);
  await addEntry(0, '12:20', 'afternoon_snack', 'Ručně psané', [part('něco', 3, 5)], null);
  await addEntry(0, '12:21', 'afternoon_snack', 'Smažená cibulka', [part('cibulka', 3, 5)], ['fried']);
  await addEntry(0, '12:22', 'afternoon_snack', 'Uzenina', [part('uzenina', 9, 13)]);
  await fresh();
  assert.match(await rowText('Zeleninová'), /Samo v pohodě/);
  assert.match(await rowText('Smažený sýr'), /Moc tuku/);
  assert.match(await rowText('Ručně'), /Nejisté/);
  assert.match(await rowText('cibulka'), /Nešetrné, smažené/);
  assert.match(await rowText('Uzenina'), /Na hraně/);
  assert.equal(await page.locator('.meals h2 small.over').count(), 1);
  await go(`/entries/${day()}/${soup.id}`);
  assert.match(await text('.entry'), /Samo v pohodě, nejvýš 5 g tuku\. Svačina ale už předtím byla přes limit: 81 z 15 g\./);
  assert.doesNotMatch(await text('.entry'), /už bylo|Do limitu se (ne)?vejd/);
  await go(`/entries/${day()}/${fried.id}`);
  assert.match(await text('.entry'), /Moc tuku\./);
});

await test('the food that takes the meal over stays red, one without values is said', async () => {
  await addEntry(0, '12:00', 'lunch', 'Polévka', [part('polévka', 13, 14)]);
  const over = await addEntry(0, '12:10', 'lunch', 'Kuře', [part('kuře', 4, 5)]);
  await fresh();
  assert.match(await rowText('Kuře'), /Moc tuku/);
  await go(`/entries/${day()}/${over.id}`);
  assert.match(await text('.entry'), /Moc tuku\. S tím, co už bylo/);
  await api('POST', '/entries', { key: newKey(), date: day(), time: '12:15', meal: 'lunch', title: 'Řízek', flags: [], items: [part('řízek', 30, 33)] });
  const failed = await addPhotoEntry({ note: 'nesmysl', date: day(), time: '12:16', meal: 'lunch' });
  await w.analysed(failed.id);
  const last = await addEntry(0, '12:20', 'lunch', 'Jablko', [part('jablko', 0.2, 0.5)]);
  await go(`/entries/${day()}/${last.id}`);
  const s = await text('.entry');
  assert.match(s, /Samo v pohodě/);
  assert.match(s, /Oběd ale už předtím byl přes limit: 52 z 15 g/);
  assert.match(s, /zapsané i jídlo bez úplných hodnot/);
});

await end();
