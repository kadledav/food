// x

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, addMeal, settled, button, text } = await start();

await test('overview: averages without today', async () => {
  for (let d = 3; d <= 9; d++) await addMeal('Oběd', 20, 'lunch', { date: day(-d) });
  await addMeal('Snídaně', 1);
  await page.goto(network.url + '/#/prehled');
  await button('Měsíc').click();
  await settled();
  const s = await api('GET', `/statistics?from=${day(-29)}&to=${day(-1)}`);
  const x = await text('.overview');
  assert.match(x, /Průměr všech zapsaných dní bez dneška je/);
  assert.ok(x.includes(`bez dneška je ${Math.round(s.average.fat_high)} g`));
});

await end();
