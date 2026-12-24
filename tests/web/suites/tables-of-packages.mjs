// A photo of the table on a package instead of copying it: one look, and the
// product is saved and written.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { unknownCode } from '../lib/codes.mjs';
import { until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const {
  page, network, test, end, api, entries, photo, startOver, fresh, button, link, reads, text, settled, online, typeCode, choosePhoto,
} = await start({ analysisDelay: 1 });

const foods = () => api('GET', '/foods');
const theEntry = async () => (await untilTrue(async () => (await entries()).length === 1 && entries()))[0];
const DOUBT = { code: 'more_energy', message: 'Energie je víc, než kolik dají živiny. Zkontroluj tuky.' };
const picture = await photo({ hue: 200 });

let code;
/** Changes what the model has read: it gets the label, or gives a failure back. */
const readsAs = (change) => {
  network.rewrite = (path, body) => {
    if (!/^\/api\/queries\/\d+$/.test(path)) return null;
    const query = JSON.parse(body);
    if (query.analysis?.state !== 'done') return null;
    const failure = change(query.label);
    return JSON.stringify(failure ? { ...query, label: null, analysis: { ...query.analysis, state: 'failed', failure } } : query);
  };
};
const testTable = (name, body) => test(name, async () => {
  network.rewrite = null;
  await startOver();
  code = unknownCode();
  await body();
});
const photographTable = async () => {
  await typeCode(code);
  await choosePhoto(picture, 'Vyfotit tabulku');
};
/** How many photos of a table the server was told to forget: they are of no use any more. */
const forgotten = () => network.seen.filter((one) => one.startsWith('DELETE /api/keys/')).length;
const confirm = () => button('Sedí, zapsat').click();

await testTable('it is right: one tap saves the food and writes it', async () => {
  await photographTable();
  await reads(/Čte se tabulka/);
  await reads(/Sedí to s obalem/);
  await page.getByLabel('Jiné množství').fill('25');
  await reads(/Tuk se vejde/);
  await confirm();
  const { items: [item] } = await theEntry();
  const [food] = await foods();
  assert.deepEqual([food.name, food.codes, food.per_100.fat], ['Ovesné sušenky, Mlýnek', [code], 18]);
  assert.deepEqual([item.fat, item.code, item.source], [4.5, code, 'own_food']);
  await until(() => assert.equal(forgotten(), 1));
  await until(async () => assert.doesNotMatch(await text(), /Načtené kódy/));
});

await testTable('too much fat for the meal is said before it is written', async () => {
  await photographTable();
  await reads(/Posoudí se, až hodnoty potvrdíš/);
  assert.equal(await button('Sedí, zapsat').count(), 0);
  await button('Sedí, posoudit').click();
  await reads(/Radši ne/);
  assert.equal((await entries()).length, 0);
  await button('Zapsat', { exact: true }).click();
  await theEntry();
});

await testTable('a name that was not on the photo is asked for, and not forgotten', async () => {
  readsAs((label) => { Object.assign(label, { name: null, doubts: [DOUBT] }); label.per_100.fat_high = 25; });
  await photographTable();
  await reads(/Jak se to jmenuje/);
  await reads(/Zkontroluj tuky/);
  await page.getByLabel('Jiné množství').fill('20');
  await confirm();
  await until(async () => assert.ok(await page.getByLabel('Jak se to jmenuje?').evaluate((input) => input === document.activeElement)));
  assert.equal((await entries()).length, 0);
  await page.getByLabel('Jak se to jmenuje?').fill('Sušenky');
  await button('nic z toho').click();
  await settled();
  assert.equal(await page.getByLabel('Jak se to jmenuje?').inputValue(), 'Sušenky');
  await confirm();
  const { title, flags } = await theEntry();
  assert.deepEqual([title, flags, (await foods())[0].flags], ['Sušenky', [], []]);
});

await testTable('who asks whether it is all right gets the judgement first', async () => {
  await fresh();
  await choosePhoto(codePhoto(code), 'Můžu tohle?');
  await button('Vyfotit tabulku').waitFor();
  await choosePhoto(picture, 'Vyfotit tabulku');
  await reads(/Sedí to s obalem/);
  await button('Sedí, posoudit').click();
  await page.locator('.advice').waitFor();
  await button(/^Zapsat/).waitFor();
  assert.equal((await entries()).length, 0);
  // Its photo is given back before the next test counts its own ones.
  await until(() => assert.equal(forgotten(), 1));
});

await testTable('no table on the photo: another photo, a value corrected in the form', async () => {
  readsAs(() => ({ code: 'no_label', message: 'Na fotce není tabulka hodnot, kterou by šlo přečíst.' }));
  await photographTable();
  await reads(/není tabulka/);
  network.rewrite = null;
  await choosePhoto(picture, 'Vyfotit znovu');
  await reads(/Sedí to s obalem/);
  assert.equal(forgotten(), 1);
  await link('Opravit').click();
  await page.waitForURL(/obal$/);
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '18');
  await page.getByLabel('Tuky (g)').fill('17');
  await button('Uložit', { exact: true }).click();
  await page.waitForURL(/kod\/[\w-]+$/);
  assert.equal((await foods())[0].per_100.fat, 17);
  await until(() => assert.equal(forgotten(), 2));
});

await testTable('a value that cannot be read is left to the person', async () => {
  readsAs((label) => { Object.assign(label.per_100, { fat: null, fat_high: null }); label.missing = ['fat']; });
  await photographTable();
  await reads(/nepodařilo přečíst všechno/);
  await link('Doplnit podle obalu').click();
  await page.waitForURL(/obal$/);
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '452');
});

await testTable('without a signal the photo waits, and the day says when it is read', async () => {
  network.down = true;
  await typeCode(code);
  await reads(/Čeká na signál/);
  await choosePhoto(picture, 'Vyfotit tabulku');
  await reads(/Fotka tabulky je uložená/);
  await link('Zpět').click();
  await reads(/Fotka tabulky čeká na signál/);
  await page.reload();
  await page.locator('.left').waitFor();
  network.down = false;
  await online();
  await reads(/Tabulka je přečtená, zkontroluj ji/);
  await page.locator('[data-focus^=scan-]').click();
  await page.getByLabel('Jiné množství').fill('25');
  await confirm();
  await theEntry();
});

await end();
