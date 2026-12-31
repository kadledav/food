// The sheet "Jinak", and a refused photo from the camera.

import assert from 'node:assert/strict';
import { until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 0 });
const { page, network, test, end, entries, addEntry, go, fresh, button, reads, text, choosePhoto, photo } = w;
const noDialog = () => until(async () => assert.equal(await page.locator('dialog').count(), 0));

await test('the other ways', async () => {
  for (const [name, f] of [['Hrozny a jogurtový nápoj', 4], ['Skyr s malinami', 3], ['Cottage s knäckebrotem', 6]]) await addEntry(-1, '14:05', 'afternoon_snack', name, [item('x', 300, 280, 10, 40, f, f)]);
  await fresh();
  await button('Jinak').click();
  await reads(/Skyr/, 'dialog');
  const box = await button('Zavřít').boundingBox();
  assert.ok(box.width >= 44 && box.height >= 44, JSON.stringify(box));
  const t = await text('dialog');
  assert.deepEqual(['Zapsat váhu', 'Můžu tohle?', 'Nové jídlo', 'Znovu', 'Zapsat ručně'].map((x) => t.indexOf(x)).every((x, i, a) => x >= 0 && (i === 0 || x > a[i - 1])), true, t);
  await button('Zavřít').click();
  await noDialog();
  for (const [name, seen] of [['Nový recept', /#\/recipes\/new/], ['Co si dát', /suggestions/], ['Minulé dotazy', /questions/], ['Zapsat ručně', /new-entry\//]]) {
    await go('/');
    await button('Jinak').click();
    await page.locator('dialog').getByRole('link', { name }).click();
    await until(async () => assert.match(page.url(), seen));
    await until(async () => assert.equal(await page.getByRole('dialog', { name: 'Jinak' }).count(), 0));
  }
  await go('/');
  await button('Jinak').click();
  await page.locator('dialog').getByRole('button', { name: /Skyr/ }).click();
  await until(async () => assert.equal((await entries()).length, 1));
});

await test('a refused photo from the camera goes back to its form', async () => {
  await fresh();
  network.rule('POST', /entries\/analyse/, 'refuse', 9);
  await choosePhoto(await photo(), 'Vyfotit');
  await reads(/Nezapsalo se/);
  await button('Upravit').click();
  await page.locator('.capture-photo img').waitFor();
  network.rules = [];
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => assert.equal((await entries()).length, 1));
});

await end();
