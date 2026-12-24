// Products that nobody knows, without fat or energy, or with Open Food Facts switched off: the way by the package.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, api, entries, settled, button, link, text, typeCode } = await start();

const count = async () => (await entries()).length;
const last = async () => (await entries()).at(-1);

await test('missing fat: no verdict, no writing, filled in by the package and found again', async () => {
  for (const e of await entries()) await api('DELETE', '/entries/' + e.id);
  await typeCode('8590000000046');
  await link('Doplnit podle obalu').waitFor();
  const x = await text('.product');
  assert.equal(await button('Zapsat').count(), 0);
  assert.ok(!/V pohodě|Opatrně/.test(x));
  await link('Doplnit podle obalu').click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Název').inputValue(), 'Šunka od kosti, Podhorská');
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '112');
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  await page.getByLabel('Tuky (g)').fill('3,1');
  await button('nic z toho').click();
  await button('Uložit').click();
  await page.locator('.advice').waitFor();
  const y = await text('.product');
  assert.match(y, /V pohodě/);
  assert.match(y, /vlastních potravin/);
  await button('Zapsat').click();
  await until(async () => assert.equal((await last()).items[0].source, 'own_food'));
});

await test('not known: a way on, and the code goes with the photo of the table', async () => {
  await typeCode('8590000000992');
  await link('Doplnit podle obalu').waitFor();
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit tabulku').click()]);
  await ch.setFiles(codePhoto('8590000000992'));
  await page.locator('.capture img').waitFor();
  await settled();
  assert.match(await text('dialog h2'), /Tabulka z obalu/);
  await page.locator('#note').fill('obal');
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await page.locator('.left').waitFor();
  const kept = await until(async () => {
    const k = await page.evaluate(() => Object.entries(localStorage).find(([n]) => n.endsWith('.labelled'))?.[1]);
    assert.match(k ?? '', /8590000000992/);
    return k;
  });
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('unclear energy of the server: by the package, no verdict, the missing fields are empty', async () => {
  await typeCode('8590000000176');
  await link('Doplnit podle obalu').waitFor();
  const x = await text('.product');
  assert.match(x, /energie/);
  assert.match(x, /tuk/);
  assert.equal(await button('Zapsat').count(), 0);
  assert.equal(await page.locator('.advice').count(), 0);
  await link('Doplnit podle obalu').click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '');
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  assert.notEqual(await page.getByLabel('Bílkoviny (g)').inputValue(), '');
});

for (const [code, name] of [
  ['8590000000121', 'zero'],
  ['8590000000138', 'prepared'],
  ['8590000000145', 'saturated'],
])
  await test(name, async () => {
    await typeCode(code);
    await (name === 'saturated' ? link('Doplnit podle obalu') : page.locator('.product .doubts')).waitFor();
    await settled();
    const j = await api('GET', '/barcodes/' + code);
    if (name === 'saturated') {
      assert.equal(await button('Zapsat').count(), 0);
      assert.equal(j.verdict, null);
    } else assert.ok(j.verdict?.level !== 'ok' && !/V pohodě/.test(await text('.product')));
  });

await test('the source does not answer: a sentence, another try, the row stays', async () => {
  await typeCode('8590000000091');
  await button('Zkusit znovu').waitFor({ timeout: 20000 });
  await link('Zpět').click();
  await page.getByText('Načtené kódy').waitFor();
  await page.locator('.meals .meal').first().click();
  await button('Zahodit').click();
  await page.locator('.left').waitFor();
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('a code of a shop: a photo of the meal instead', async () => {
  await typeCode('2000000000008');
  await button('Vyfotit jídlo').waitFor();
  assert.equal(await link('Doplnit podle obalu').count(), 0);
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit jídlo').click()]);
  const n = await count();
  await ch.setFiles(codePhoto(null));
  await page.locator('.capture img').waitFor();
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await page.locator('.left').waitFor();
  await until(async () => assert.equal(await count(), n + 1));
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await end();
