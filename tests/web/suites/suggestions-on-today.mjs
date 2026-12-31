// The quiet line on today that offers the next meal, from a diary of 56 days.

import assert from 'node:assert/strict';

import { addLongDiary } from '../lib/diary.mjs';
import { day, sleep } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addPhotoEntry, analysed, changeProfile, settled, go, text } = await start();

await test('nothing to offer on an empty diary', async () => {
  await page.goto(network.url);
  await page.locator('.left').waitFor();
  await settled();
  assert.equal(await page.locator('.quiet-link').count(), 0);
});

await addLongDiary({ api, addPhotoEntry, analysed, changeProfile });

let meal = '';

await test('the usual lunch stands there first, never both', async () => {
  await go('/');
  await page.locator('.usual').waitFor();
  await settled();
  assert.equal(await page.locator('.quiet-link').count(), 0);
  await addEntry(0, '12:00', 'lunch', 'Polévka', [item('polévka', 300, 120, 5, 18, 2)]);
});

await test('today offers the next meal, quietly, the link opens that meal', async () => {
  await go('/x');
  await go('/');
  await page.locator('.quiet-link').waitFor();
  assert.equal(await page.locator('.usual').count(), 0);
  const x = await text('.quiet-link');
  assert.match(x, /^Co si dát k/);
  assert.ok(!/\d/.test(x));
  await page.locator('.quiet-link a').click();
  await page.getByRole('heading', { name: 'Co si dát' }).waitFor();
  await page.locator('.again-list').waitFor();
  meal = await page.locator('#suggested-meal').inputValue();
  assert.match(page.url(), new RegExp(meal + '$'));
});

await test('another day has no offer; a failing one breaks nothing', async () => {
  await go('/day/' + day(-1));
  await settled();
  assert.equal(await page.locator('.quiet-link').count(), 0);
  network.rule('GET', /suggestions/, 'cut', 99);
  await go('/');
  await settled();
  assert.equal(await page.locator('.unloaded').count(), 0);
  assert.equal(await page.locator('.left').count(), 1);
});

await test('fits, only careful: one thought', async () => {
  for (const m of ['lunch', 'dinner']) {
    await go('/suggestions/' + m);
    await page.locator('.again-list').waitFor();
    const x = await text('main');
    assert.ok(!/Opatrně/.test(x));
    if (/jen pozor/.test(x)) assert.match(x, /Vejde se, jen pozor: /);
  }
});

await test('fits, but near the limit: said in one sentence', async () => {
  const ids = [];
  for (const d of [-1, -2, -3])
    ids.push(
      (
        await api('POST', '/entries', {
          key: newKey(),
          date: day(d),
          time: '08:00',
          meal: 'breakfast',
          title: 'Míchaná vajíčka',
          items: [item('vajíčka', 150, 220, 15, 2, 13, 14)],
          flags: [],
        })
      ).id,
    );
  await go('/suggestions/breakfast');
  await page.locator('.again-list').waitFor();
  const x = await text('main');
  assert.match(x, /Vejde se, jen pozor: dost tuku/);
  assert.ok(!/Opatrně/.test(x));
  for (const id of ids) await api('DELETE', '/entries/' + id);
});

await test('that meal eaten: the next one, or none', async () => {
  const s = await api('GET', '/suggestions');
  await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: null,
    meal: s.meal,
    title: 'Něco',
    items: [item('něco', 100, 100, 2, 10, 1, 1)],
    flags: [],
  });
  await go('/');
  await sleep(1200);
  const n = await page.locator('.quiet-link').count();
  if (n) assert.ok(!(await page.locator('.quiet-link a').getAttribute('href')).endsWith('/' + s.meal));
});

await end();
