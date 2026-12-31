// Fat is written one way: its upper estimate; the range only where the meal is taken apart.

import assert from 'node:assert/strict';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 0 });
const { page, test, end, api, addEntry, go, fresh, text } = w;
await api('PUT', '/profile', { ...(await api('GET', '/profile')).profile }).catch(() => {});

await test('one way of writing fat', async () => {
  await addEntry(0, '08:01', 'breakfast', 'Smažený sýr', [item('sýr', 200, 900, 60, 30, 30, 1)].map((i) => ({ ...i, fat_high: 81 })));
  const soup = await addEntry(0, '12:20', 'lunch', 'Polévka', [{ ...item('polévka', 300, 95, 3, 13, 3, 2), fat: 3, fat_high: 5 }]);
  await fresh();
  await page.locator('a.meal', { hasText: 'Polévka' }).click();
  await page.getByRole('heading', { name: 'Příště bez focení' }).waitFor();
  let t = await text();
  assert.match(t, /Dnes jsi 36 g přes limit, z toho tímhle až 5 g\./);
  assert.match(t, /3 až 5 g/);
  await go('/');
  await page.locator('a.meal', { hasText: 'Smažený sýr' }).click();
  await page.getByRole('heading', { name: 'Příště bez focení' }).waitFor();
  t = await text();
  assert.match(t, /Tímhle až 81 g tuku, dnes jsi 36 g přes limit\./);
  assert.equal(t.match(/30 až 81/g).length, 2, t);
  await go('/overview');
  await page.getByText('Odkud byl tuk').waitFor();
  t = await text();
  assert.match(t, /až 81 g tuku/);
  assert.doesNotMatch(t, /\d až \d+ g tuku/);
});

await end();
