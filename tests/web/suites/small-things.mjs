// A goal on the first day, short titles of days, whole grams, one way out of all sheets.

import assert from 'node:assert/strict';
import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, test, end, entries, addEntry, go, leaveBy, fresh, button, dialogButton, noDialog, pickPhoto, photo, reads, text, api } = await start({ analysisDelay: 0 });

await test('the first day offers a goal', async () => {
  await fresh();
  await reads(/Dnes ještě nic zapsaného/);
  await page.getByRole('link', { name: 'Nastavit cíl' }).click();
  await reads(/[Cc]íl/);
});

await test('titles of days', async () => {
  const title = async (offset) => { await go(`/den/${day(offset)}`); return text('h1'); };
  assert.match(await title(-3), /^(Pondělí|Úterý|Středa|Čtvrtek|Pátek|Sobota|Neděle) \d+\. \d+\.( \d{4})?$/);
  assert.match(await title(-400), /^\S+ \d+\. \d+\. \d{4}$/);
  assert.match(await title(-1), /^Včera \| /);
});

await test('whole grams, exact values', async () => {
  const e = await addEntry(0, '12:05', 'lunch', 'Kuře', [item('kuře', 82.5, 140, 20, 0, 3.3, 3.3), item('sůl', 2.5, 0, 0, 0, 0, 0)]);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  await page.locator('.items-edit').waitFor();
  assert.deepEqual(await page.locator('.item-grams input').evaluateAll((all) => all.map(({ value }) => value)), ['83', '2,5']);
  await button('Uložit').click();
  await until(async () => assert.doesNotMatch(page.url(), /upravit/));
  assert.equal((await entries())[0].items[0].grams, 82.5);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  await page.locator('.item-grams input').first().fill('165');
  await leaveBy(button('Uložit'));
  await until(async () => assert.equal((await entries())[0].items[0].kcal, 280));
});

await test('the same way out of all sheets', async () => {
  await fresh();
  const cancel = () => page.locator('dialog').last().getByRole('button', { name: 'Zrušit', exact: true });
  for (const name of [/váhu/, /Potíže/, /Napsat/, /Čárový/]) {
    await button('Jinak').click();
    await page.locator('dialog').getByRole('button', { name }).last().click();
    await cancel().click();
    await noDialog();
  }
  await pickPhoto(await photo({ hue: 80 }));
  await page.locator('.capture-photo img').waitFor();
  await cancel().click();
  await dialogButton('Zahodit').click();
  await noDialog();
});

await end();
