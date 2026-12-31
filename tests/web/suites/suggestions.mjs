// "Co si dát": what still fits today.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, entries, addEntry, addPhotoEntry, wipe, settled, go, fresh, button, link, text } =
  await start();

const today = () => api('GET', `/days/${day()}`);

await test('nothing known yet: said so, no list', async () => {
  await go('/');
  await button('Jinak').click();
  await link('Co si dát').click();
  await page.getByText('Zatím není z čeho vybírat').waitFor();
  assert.equal(await page.locator('.again').count(), 0);
});

for (const d of [2, 4, 6, 8]) {
  await addEntry(-d, '12:00', 'lunch', 'Kuře s rýží', [item('kuře', 300, 435, 45, 50, 4, 8)]);
  await addEntry(-d, '18:00', 'dinner', 'Losos s bramborem', [item('losos', 300, 520, 35, 40, 12, 14)]);
  await addEntry(-d, '12:30', 'lunch', 'Smažený sýr', [item('smažený sýr', 300, 800, 30, 60, 40, 52)], ['fried']);
  await addEntry(-d, '18:30', 'dinner', 'Pálivé fazole', [item('fazole', 300, 390, 20, 60, 3, 5)], ['spicy', 'bloating']);
}

await test('what fits, with fat and energy, one tap writes it and undo takes it back', async () => {
  await go('/suggestions');
  await page.getByLabel('Které jídlo').selectOption('lunch');
  await page.locator('.again').first().waitFor();
  const s = await api('GET', '/suggestions?meal=lunch');
  assert.ok(s.suggestions.length >= 3, JSON.stringify(s).slice(0, 300));
  const x = await text('.plain-page');
  assert.equal(await page.locator('.again', { hasText: 'Smažený' }).count(), 0);
  assert.match(x, /Smažený sýr \| 52 g tuku, na dnešek zbývá jen 50 g/);
  assert.match(x, /8 g tuku, 435 kcal/);
  assert.match(x, /Dnes zbývá 50 g tuku/);
  assert.equal(await page.locator('.again').count(), s.suggestions.length);
  network.rule('POST', /\/copy$/, 'lose', 1);
  await button(/Kuře s rýží/).click();
  await page.locator('.just-written').getByText('Kuře s rýží').waitFor();
  await until(async () => {
    const e = (await today()).entries;
    assert.equal(e.length, 1);
    assert.equal(e[0].meal, 'lunch');
  }, 15000);
  await sleep(4000);
  assert.equal((await today()).entries.length, 1);
  await until(async () => assert.equal(await page.locator('a.meal').count(), 1));
  await page.locator('.just-written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await today()).entries.length, 0));
});

await test('a meal without values: said that less is left', async () => {
  const m = await addPhotoEntry({ note: 'nesmysl', date: day(), time: '00:05' });
  await until(async () => assert.equal((await today()).entries[0].analysis.state, 'failed'));
  await go('/suggestions');
  await page.getByText('1 dnešní jídlo tu není započítané').waitFor();
  assert.match(await text('.plain-page'), /zbývá nejvýš 50 g/);
  await api('DELETE', '/entries/' + m.id);
});

await test('nothing fits: why', async () => {
  const m = await addEntry(0, '00:05', 'breakfast', 'Pizza', [item('pizza', 400, 1100, 40, 90, 48, 49)]);
  await go('/suggestions');
  await page.getByLabel('Které jídlo').selectOption('lunch');
  await page.getByText('Celé se teď nevejde').waitFor();
  const n = await addEntry(0, '00:06', 'breakfast', 'Máslo', [item('máslo', 10, 75, 0, 0, 8)]);
  await go('/suggestions');
  await page.getByText('Dnešní tuk je vyčerpaný').waitFor();
  for (const e of [m, n]) await api('DELETE', '/entries/' + e.id);
});

await test('what does not fit says why', async () => {
  const eaten = await addEntry(0, '12:00', 'lunch', 'Jablko', [item('jablko', 150, 80, 0, 20, 8)]);
  await go('/suggestions/lunch');
  await page.getByText('Teď se nevejde').waitFor();
  const screen = await text('.plain-page');
  assert.match(screen, /Losos s bramborem \| 14 g tuku, k obědu už zbývá jen 7 g/);
  assert.match(screen, /Smažený sýr \| 52 g tuku, na dnešek zbývá jen 42 g/);
  await api('DELETE', `/entries/${eaten.id}`);
});

await test('without a signal: no old advice', async () => {
  await go('/suggestions');
  network.down = true;
  await page.getByLabel('Které jídlo').selectOption('dinner');
  await page.getByText('Bez signálu nejde zjistit').waitFor();
  assert.equal(await page.locator('.again').count(), 0);
  network.down = false;
  await page.locator('.again').first().waitFor({ timeout: 20000 });
});

await test('not offered on another day', async () => {
  await go('/day/' + day(-2));
  await button('Jinak').click();
  assert.equal(await link('Co si dát').count(), 0);
  await page.keyboard.press('Escape');
  await go('/');
  await button('Jinak').click();
  await settled();
});

await wipe();

await test('names the limit of the meal', async () => {
  await wipe();
  for (const d of [2, 3, 4])
    await api('POST', '/entries', {
      key: newKey(),
      date: day(-d),
      time: '12:00',
      meal: 'lunch',
      title: 'Řízek',
      flags: [],
      items: [item('řízek', 300, 600, 25, 35, 30)],
    });
  await fresh();
  await go('/suggestions/lunch');
  await page
    .getByText('z častých jídel')
    .first()
    .waitFor()
    .catch(() => {});
  let x = await text();
  assert.match(x, /Řízek \| 30 g tuku, limit na jedno jídlo je 15 g/);
  assert.ok(!/tu chybí/.test(x));
  await addEntry(0, '00:05', 'breakfast', 'Slanina', [item('slanina', 100, 300, 5, 1, 30)]);
  await go('/');
  await go('/suggestions/lunch');
  await until(async () => assert.match(await text(), /Řízek \| 30 g tuku, na dnešek zbývá jen 20 g/));
  for (const d of [2, 3, 4]) for (const e of await entries(-d)) await api('DELETE', '/entries/' + e.id);
  await wipe();
});

await end();
