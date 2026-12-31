// How much fits now, next to the rest of the day; a meal that is being computed moves nothing.

import assert from 'node:assert/strict';
import { day, now } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 3 });
const { page, test, end, addMeal, addEntry, text, ask, network, reads, go, addPhotoEntry, analysed, fresh } = w;
const right = () => page.locator('.left-now');

await test('what fits now stands next to the rest of the day', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Kaše', [item('kaše', 300, 400, 10, 30, 12, 14)]);
  await addEntry(0, '12:00', 'morning_snack', 'Oběd', [item('oběd', 300, 700, 10, 30, 12, 15)]);
  await addEntry(0, '12:20', 'lunch', 'Skyr s malinami', [item('skyr', 300, 200, 10, 30, 3, 3)]);
  await fresh();
  assert.match(await text('.left'), /18 \| g tuku \| teď nejvýš \| 12 g \| na oběd|teď nejvýš/);
  assert.match(await text('.left-now'), /teď nejvýš \| 12 g \| na oběd/);
  await go('/den/' + day(-1));
  assert.equal(await right().count(), 0);
  // The day leaves less than the meal.
  await addEntry(0, '08:01', 'breakfast', 'Máslo', [item('máslo', 10, 90, 0, 0, 10, 10)]);
  await fresh();
  assert.match(await text('.left-now'), /8 g/);
  await ask('listek');
  assert.match(await text(), /Na oběd zbývá 8 g\./);
  assert.doesNotMatch(await text(), /už máš/);
  await addEntry(0, '08:02', 'breakfast', 'Máslo', [item('máslo', 10, 90, 0, 0, 10, 10)]);
  await fresh();
  assert.equal(await right().count(), 0);
  await w.changeProfile({ diet: { enabled: false } });
  await fresh();
  assert.equal(await right().count(), 0);
  await w.changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
});

await test('a meal that is being computed moves nothing', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Kaše', [item('kaše', 300, 400, 10, 30, 12, 14)]);
  await addEntry(0, '12:20', 'lunch', 'Skyr s malinami', [item('skyr', 300, 200, 10, 30, 3, 3)]);
  await fresh();
  const height = () => page.locator('.day-top').evaluate((e) => e.getBoundingClientRect().height);
  const before = await height();
  await addPhotoEntry({ note: 'polévka', date: day(), time: now() });
  await fresh();
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  assert.match(await text('.left-counting'), /jedno jídlo se ještě počítá/);
  assert.match(await text('.eaten'), /Tuky \| aspoň(?: \| )?17 \/ 50 g/);
  assert.equal(await right().count(), 0);
  assert.equal(await height(), before);
  await reads(/teď nejvýš/, '.left', 9000);
  assert.equal(await height(), before);
  // A failed one keeps its own line.
  const { id } = await addPhotoEntry({ note: 'nesmysl', date: day(), time: '08:05' });
  await analysed(id);
  await fresh();
  assert.match(await text('.day-top'), /„nesmysl“ nemá hodnoty\. Doplnit/);
});

await test('without a signal it is not said', async () => {
  await addMeal('Skyr', 3, 'breakfast');
  await fresh();
  await right().waitFor();
  network.down = true;
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await page.reload();
  await reads(/Bez signálu/, '.bar');
  assert.equal(await right().count(), 0);
});

await end();
