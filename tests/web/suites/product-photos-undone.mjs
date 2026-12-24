// "Vrátit" after a product written from a photo gives the photo back.

import assert from 'node:assert/strict';

import { codePhoto, moduleOf } from '../lib/barcode-pictures.mjs';
import { sleep, until } from '../lib/time.mjs';
import { start, YOGURT, BISCUITS } from '../lib/world.mjs';

const {
  page,
  network,
  test,
  end,
  entries,
  wipe,
  settled,
  go,
  button,
  link,
  dialogButton,
  text,
  noDialog,
  choosePhoto,
  openProduct,
} = await start({ beforeEach: 'startOver' });

const formButton = (name) => page.locator('.capture').getByRole('button', { name });
/** Throws the filled form of a meal away. */
const throwAway = async () => {
  await formButton('Zahodit').click();
  await dialogButton('Zahodit').click();
  await noDialog();
};
const share = (part, options = {}) => codePhoto(BISCUITS, { module: moduleOf(part), angle: 3, ...options });
const photograph = async (file, opener = 'Vyfotit') => {
  await go('/');
  await choosePhoto(file, opener);
};

await test('Vrátit after Zapsat výrobek: the form with its note, time and photo, also after a reload', async () => {
  await wipe();
  await photograph(share(0.2));
  await page.locator('#note').fill('s čajem');
  await button('Ukázat výrobek').click();
  await page.locator('.advice').waitFor();
  await button('Zapsat výrobek').click();
  await until(async () => assert.equal((await entries()).length, 1));
  await page.locator('.just-written').getByText('Zapsáno').waitFor();
  await button('Vrátit').click();
  await page.locator('.capture img').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 's čajem');
  await page.getByText('Na fotce je čárový kód').waitFor();
  await until(async () => assert.equal((await entries()).length, 0));
  await page.reload();
  await page.locator('.capture img').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 's čajem');
  await formButton('Zapsat').click();
  const e = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.ok(e.analysis.photo);
  assert.equal(e.analysis.note, 's čajem');
  await settled();
  assert.equal(await page.locator('dialog').count(), 0);
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('the same without a signal', async () => {
  await wipe();
  await photograph(share(0.45));
  await page.locator('.advice').waitFor();
  network.down = true;
  await button('Zapsat výrobek').click();
  await page.locator('.just-written').getByText('Máslové').waitFor();
  await button('Vrátit').click();
  await page.locator('.capture img').waitFor();
  network.down = false;
  await formButton('Zapsat').click();
  const e = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    assert.ok(l[0].analysis);
    return l[0];
  }, 40000);
  assert.ok(e.analysis.photo);
  await sleep(3500);
  assert.equal((await entries()).length, 1);
});

await test('undone while the answer of the server is lost', async () => {
  await wipe();
  await photograph(share(0.45));
  await page.locator('.advice').waitFor();
  network.rule('POST', /entries$/, 'lose', 1);
  await button('Zapsat výrobek').click();
  await page.locator('.just-written').getByText('Máslové').waitFor();
  await button('Vrátit').click();
  await page.locator('.capture img').waitFor();
  await until(async () => assert.equal((await entries()).length, 0), 40000);
  await throwAway();
});

await test('a question: Vrátit gives the question back', async () => {
  await wipe();
  await photograph(share(0.45), 'Můžu tohle?');
  await page.locator('.advice').waitFor();
  await button('Zapsat výrobek').click();
  await until(async () => assert.equal((await entries()).length, 1));
  await button('Vrátit').click();
  await page.locator('.capture img').waitFor();
  assert.match(await text('dialog h2'), /Můžu tohle/);
  await throwAway();
});

await test('without a photo Vrátit opens nothing and the bar has one row', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill(BISCUITS);
  await button('Najít').click();
  await page.locator('.advice').waitFor();
  assert.equal(await button('Zapsat', { exact: true }).count(), 1);
  const z = await button('Zapsat').boundingBox(),
    q = await link('Zpět').boundingBox();
  assert.ok(Math.abs(z.y + z.height / 2 - q.y - q.height / 2) < 2);
  await button('Zapsat').click();
  await until(async () => assert.equal((await entries()).length, 1));
  await button('Vrátit').click();
  await until(async () => assert.equal((await entries()).length, 0));
  await settled();
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('a newer meal replaces the way back of the older one', async () => {
  await wipe();
  await openProduct(YOGURT);
  await button('Zapsat').click();
  await button(/Vrátit.*jogurt/).waitFor();
  await button('Jinak').click();
  await button('Napsat').first().click();
  await page.locator('#note').fill('rohlík');
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.equal(await page.locator('.just-written .written').count(), 0));
  await until(async () => assert.equal((await entries()).length, 2));
  await openProduct(YOGURT);
  await button('Zapsat').click();
  await button(/Vrátit.*jogurt/).waitFor();
  await openProduct(BISCUITS);
  await button('Zapsat').click();
  await button(/Vrátit.*sušenky/).waitFor();
  assert.equal(await button('Vrátit').count(), 1);
  await until(async () => assert.equal((await entries()).length, 4));
  await button('Vrátit').click();
  await until(async () => {
    const l = await entries();
    assert.equal(l.length, 3);
    assert.ok(!l.some((e) => /sušenky/.test(e.items[0]?.name)));
  });
  await wipe();
});

await end();
