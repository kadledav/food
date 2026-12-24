// Products that nobody knows, without fat or energy, or with Open Food Facts switched off: the way by the package.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, api, entries, settled, button, link, text, typeCode, formButton } = await start({
  beforeEach: 'startOver',
});

const count = async () => (await entries()).length;
const last = async () => (await entries()).at(-1);

await test('missing fat: no verdict, no writing, filled in by the package and found again', async () => {
  for (const e of await entries()) await api('DELETE', '/entries/' + e.id);
  await typeCode('8590000000046');
  await link('Opsat z obalu').waitFor();
  const x = await text('.product');
  assert.equal(await button('Zapsat').count(), 0);
  assert.ok(!/V pohodě|Opatrně/.test(x));
  await link('Opsat z obalu').click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Název').inputValue(), 'Šunka od kosti, Podhorská');
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '112');
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  await page.getByLabel('Tuky (g)').fill('3,1');
  await button('Uložit').click();
  await page.locator('.advice').waitFor();
  // Asked where the answer changes the verdict.
  await button('nic z toho').click();
  await until(async () => assert.match(await text('.advice'), /V pohodě/));
  const y = await text('.product');
  assert.match(y, /V pohodě/);
  assert.match(y, /vlastních potravin/);
  await button('Zapsat').click();
  await until(async () => assert.equal((await last()).items[0].source, 'own_food'));
});

await test('unclear energy of the server: by the package, no verdict, the missing fields are empty', async () => {
  await typeCode('8590000000176');
  await link('Opsat z obalu').waitFor();
  const x = await text('.product');
  assert.match(x, /energie/);
  assert.match(x, /tuk/);
  assert.equal(await button('Zapsat').count(), 0);
  assert.equal(await page.locator('.advice').count(), 0);
  await link('Opsat z obalu').click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '');
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  assert.notEqual(await page.getByLabel('Bílkoviny (g)').inputValue(), '');
});

await test('more saturated fat than fat: no verdict, only the way by the package', async () => {
  await typeCode('8590000000145');
  await link('Opsat z obalu').waitFor();
  assert.equal(await button('Zapsat').count(), 0);
  assert.equal((await api('GET', '/barcodes/8590000000145')).verdict, null);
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
  assert.equal(await link('Opsat z obalu').count(), 0);
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit jídlo').click()]);
  const n = await count();
  await ch.setFiles(codePhoto(null));
  // Written at once, as any meal from the camera.
  await page.locator('.left').waitFor();
  await until(async () => assert.equal(await count(), n + 1));
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await end();
