// A finger that taps "Zapsat" of the photo form just when the product comes instead of it.

import assert from 'node:assert/strict';

import { codePhoto, slantedPhoto } from '../lib/barcode-pictures.mjs';
import { sleep, until } from '../lib/time.mjs';
import { BISCUITS, start } from '../lib/world.mjs';

const { page, test, end, entries, wipe, settled, go, startOver, button, pickPhoto, formButton, throwAway } = await start();

/** From the gallery: a meal from the camera has no form. */
const photograph = async (file) => {
  await go('/');
  await pickPhoto(file);
};
let place;

await test('where Zapsat of the photo form stands', async () => {
  await photograph(codePhoto(null));
  await formButton('Zapsat').waitFor();
  await page.locator('.capture img').waitFor();
  await settled();
  place = await formButton('Zapsat').boundingBox();
  await throwAway();
});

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

for (const [name, s] of [
  ['small', 0.2],
  ['small and slanted', 0.27],
  ['large', 0.45],
])
  await test(`reflex taps, ${name}`, async () => {
    const said = [];
    for (const [turn, at] of [100, 200, 300, 450, 600, 800, 1100, 1600, 2000].entries()) {
      // Of three places in the button always other two.
      const places = [
        [0.5, 0.5],
        [0.5, 0.03],
        [0.15, 0.9],
      ].filter((_, index) => index !== turn % 3);
      for (const [dx, dy] of places) {
        await wipe();
        await photograph(slantedPhoto(BISCUITS, s, name.includes('sl') ? { angle: 18 } : {}));
        await sleep(at);
        const before = await page.evaluate(() =>
          document.querySelector('.capture') ? 'form' : document.querySelector('.product') ? 'product' : 'day',
        );
        const [x, y] = [place.x + place.width * dx, place.y + place.height * dy];
        await page.touchscreen.tap(x, y);
        // A person sees what has happened and only then taps again.
        await sleep(700);
        let written = await entries();
        const after = written.length
          ? 'written'
          : await page.evaluate(() =>
              document.querySelector('.capture') ? 'form' : document.querySelector('.product') ? 'product' : 'day',
            );
        if (!written.length) {
          assert.equal(after, 'form', `at ${at}: ${before} -> ${after}`);
          await page.touchscreen.tap(x, y);
          written = await until(async () => {
            const l = await entries();
            assert.equal(l.length, 1, `at ${at} ${dx}:${dy} ${before}>${after}`);
            return l;
          });
        }
        assert.equal(written.length, 1);
        assert.ok(
          written[0].analysis?.photo,
          `the photo went with it, at ${at} ${dy} ${before}>${after} ${said.length} ${JSON.stringify(written[0]).slice(0, 600)}`,
        );
        assert.ok(!written[0].items.some((i) => i.code));
        said.push(`${at}:${before}>${after}`);
        assert.equal(await page.locator('.product').count(), 0);
      }
    }
  });

await end();
