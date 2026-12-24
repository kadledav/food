// The product comes instead of the photo form, and what stands where "Zapsat" was.

import assert from 'node:assert/strict';

import { slantedPhoto } from '../lib/barcode-pictures.mjs';
import { reflexes } from '../lib/reflexes.mjs';
import { BISCUITS, start } from '../lib/world.mjs';

const world = await start();
const { page, test, end, settled, go, startOver, button, pickPhoto, formButton, throwAway } = world;

const { photograph, placeOfWrite } = reflexes(world);
let place;

await test('where Zapsat of the photo form stands', async () => { place = await placeOfWrite(); });

await test('a large code: the product, and the whole old place belongs to Rozebrat fotku', async () => {
  await photograph(slantedPhoto(BISCUITS, 0.45));
  await page.locator('.advice').waitFor();
  const o = await button('Rozebrat fotku').boundingBox(),
    w = await button('Zapsat výrobek').boundingBox();
  assert.ok(w.y + w.height <= place.y - 6 && o.y <= place.y + 0.5, 'write over the old place');
  assert.ok(o.x <= place.x + 10 && o.x + o.width >= place.x + place.width - 10);
  await startOver();
});

await test('today is never uncovered between the form and the product', async () => {
  await go('/');
  await page.evaluate(() => {
    window.uncovered = 0;
    let hasForm = false;
    new MutationObserver(() => {
      const isThere = Boolean(document.querySelector('.capture'));
      hasForm ||= isThere;
      if (hasForm && !isThere && !document.querySelector('.product')) window.uncovered++;
    }).observe(document.body, { childList: true, subtree: true, attributes: true });
  });
  await pickPhoto(slantedPhoto(BISCUITS, 0.45));
  await page.locator('.advice').waitFor();
  assert.equal(await page.locator('dialog').count(), 0);
  assert.equal(await page.evaluate(() => window.uncovered), 0);
  await startOver();
});

await test('a small code: only a line, and nothing moves under the finger', async () => {
  await photograph(slantedPhoto(BISCUITS, 0.2));
  await page.locator('.capture img').waitFor();
  await page.getByText('Na fotce je čárový kód').waitFor();
  await settled();
  const n = await formButton('Zapsat').boundingBox();
  assert.ok(Math.abs(n.y - place.y) < 1.5 && Math.abs(n.x - place.x) < 1.5);
  await button('Ukázat výrobek').click();
  await page.locator('.advice').waitFor();
  await button('Rozebrat fotku').click();
  await page.locator('.capture img').waitFor();
  await throwAway();
});

await end();
