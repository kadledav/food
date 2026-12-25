// A meal without values is a link to it; everything to correct a meal is in one sheet.

import assert from 'node:assert/strict';
import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 0 });
const { page, test, end, entries, addEntry, addPhotoEntry, analysed, go, fresh, button, reads, text, dialogButton, network } = w;
const noDialog = () => until(async () => assert.equal(await page.locator("dialog").count(), 0));
const paid = async () => (await w.api('GET', '/session')).analyses.spent;

await test('14: a meal without values is a link to it', async () => {
  await addEntry(0, '08:05', 'breakfast', 'Ovesná kaše', [item('kaše', 300, 280, 10, 40, 5, 5)]);
  const { id } = await addPhotoEntry({ note: 'nesmysl', date: day(), time: '10:00', meal: 'morning_snack' });
  await analysed(id);
  await fresh();
  await reads(/„nesmysl“ nemá hodnoty\. Doplnit/, '.day-top');
  await page.locator('a.incomplete').click();
  await reads(/Bez hodnot\. Rozbor vrátil nesmyslné hodnoty/);
  await page.getByRole('heading', { name: 'Zkusit to znovu' }).waitFor();
  assert.equal(await button('Opravit', { exact: true }).count(), 0);
});

await test('14: an old one says nothing about now', async () => {
  await page.evaluate(() => 0);
  const words = await page.evaluate(async () => { const { failureWords: f } = await import('/js/parts.js');
    const e = (date, code) => ({ date, time: '12:00', analysis: { failure: { code, message: 'X' } } });
    return [f(e('2020-01-01', 'unavailable')), f(e('2020-01-01', 'unavailable'), { isNew: true }), f(e('2020-01-01', 'daily_limit')), f(e('2020-01-01', 'spending_limit')), f(e('2020-01-01', 'no_food')), f(e('2020-01-01', 'not_allowed'))]; });
  assert.deepEqual(words, ['', 'X', '', '', 'X', '']);
});
const open = async (e) => { await go(`/zaznam/${day()}/${e.id}`); await page.getByRole('heading', { name: 'Z čeho se to skládá' }).waitFor(); };

await test('8: one bar, one sheet, a sentence', async () => {
  const e = await addPhotoEntry({ hue: 40, note: 'rizoto', date: day(), time: '12:05', meal: 'lunch' });
  await analysed(e.id);
  await fresh();
  await open(e);
  assert.doesNotMatch(await text(), /Nový rozbor|Bylo to jinak/);
  await button('Opravit', { exact: true }).click();
  await reads(/Napiš, co je jinak/, 'dialog');
  await dialogButton('Zrušit').click();
  await noDialog();
  await button('Opravit', { exact: true }).click();
  await page.getByLabel('Napiš, co je jinak').fill('bylo toho půl');
  await dialogButton('Zrušit').click();
  await reads(/Zahodit opravu\?/, 'dialog:last-of-type');
  await dialogButton('Nechat').click();
  assert.equal(await page.getByLabel('Napiš, co je jinak').inputValue(), 'bylo toho půl');
  const before = await paid();
  await dialogButton('Opravit větou').click();
  await noDialog();
  await reads(/Opraveno: bylo toho půl/);
  assert.equal(await paid(), before + 1);
  await button('Opravit', { exact: true }).click();
  await page.locator('dialog').getByRole('link', { name: 'Upravit složení' }).click();
  await until(async () => assert.match(page.url(), /upravit$/));
  await noDialog();
  await page.goBack();
  await page.getByRole('heading', { name: 'Z čeho se to skládá' }).waitFor();
  await button('Opravit', { exact: true }).click();
  await dialogButton('Nový rozbor').click();
  await dialogButton('Zkusit přesněji').click();
  await noDialog();
  await until(async () => { const one = (await entries())[0]; assert.equal(one.analysis.state, 'done'); assert.equal(one.analysis.precise, true); }, 20000);
});

await test('8: a sentence that waits, and one refused', async () => {
  const e = await addPhotoEntry({ note: 'rizoto', date: day(), time: '12:05', meal: 'lunch' });
  await analysed(e.id);
  await fresh();
  await open(e);
  network.down = true;
  await button('Opravit', { exact: true }).click();
  await page.getByLabel('Napiš, co je jinak').fill('odmitni');
  await dialogButton('Opravit větou').click();
  await noDialog();
  await reads(/Oprava \| odmitni/);
  assert.equal(await button('Opravit', { exact: true }).count(), 0);
  network.down = false;
  await w.online();
  await reads(/opravit nešlo/, '#screen', 20000);
  await button('Opravit', { exact: true }).click();
  assert.equal(await page.getByLabel('Napiš, co je jinak').inputValue(), 'odmitni');
  await dialogButton('Zrušit').click();
  await noDialog();
});

await end();
