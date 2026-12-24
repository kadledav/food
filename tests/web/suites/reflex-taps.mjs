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

await test('Zapsat of the form writes at every step of the way to the product', async () => {
  /** The steps are what a slow phone makes long: each time something is stored, and the change of the address. */
  const tapAt = (step) => page.evaluate((wanted) => {
    window.steps = 0;
    window.tapped = false;
    const reached = () => {
      if (++window.steps !== wanted) return;
      const submit = document.querySelector('.capture .primary');
      if (!submit) return;
      window.tapped = true;
      submit.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      submit.click();
    };
    const { put } = IDBObjectStore.prototype;
    IDBObjectStore.prototype.put = function (...values) {
      const request = put.apply(this, values);
      reached();
      request.addEventListener('success', () => setTimeout(reached));
      return request;
    };
    addEventListener('hashchange', reached);
  }, step);
  let tapped = 0;
  for (let step = 1; ; step++) {
    await startOver();
    await tapAt(step);
    await pickPhoto(slantedPhoto(BISCUITS, 0.45));
    await until(async () => assert.ok(await page.evaluate(() => window.tapped) || (await page.locator('.advice').count()) > 0));
    if (!await page.evaluate(() => window.tapped)) break;
    tapped++;
    const [entry] = await until(async () => {
      const all = await entries();
      assert.equal(all.length, 1, `step ${step}`);
      return all;
    });
    assert.ok(entry.analysis?.photo, `step ${step}`);
    await until(async () => assert.equal(await page.locator('.product, .capture').count(), 0, `step ${step}`));
    // The day where it stands, with the offer of the product.
    await button('Ukázat výrobek').waitFor();
    assert.equal((await entries()).length, 1);
  }
  assert.ok(tapped >= 4, `${tapped} steps`);
});

for (const [name, s] of [
  ['small', 0.2],
  ['small and slanted', 0.27],
  ['large', 0.45],
])
  await test(`reflex taps, ${name}`, async () => {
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
        const [x, y] = [place.x + place.width * dx, place.y + place.height * dy];
        await page.evaluate(() => {
          window.hit = null;
          addEventListener('pointerdown', ({ target }) => {
            window.hit = target.closest('.capture .primary') ? 'Zapsat' : target.closest('.product') ? 'product' : `nothing (${target.localName}.${target.className})`;
          }, { capture: true, once: true });
        });
        await page.touchscreen.tap(x, y);
        const hit = await until(async () => {
          const what = await page.evaluate(() => window.hit);
          assert.ok(what);
          return what;
        });
        // A person sees what has happened and only then taps again.
        await sleep(900);
        await until(async () => assert.ok((await entries()).length > 0 || await page.locator('.capture img, .advice').count() > 0));
        await settled();
        const isWritten = (await entries()).length > 0;
        const left = isWritten ? 'written' : await page.locator('.capture').count() > 0 ? 'form' : 'product';
        const about = `at ${at} ${dx}:${dy}, ${hit} > ${left}`;
        // The product never comes over a tap on Zapsat of the form. The form may stay when its picture
        // has moved the button away from under the finger: then it still says what to tap.
        if (hit === 'Zapsat') assert.notEqual(left, 'product', about);
        // Rozebrat fotku of the product leads back to the form and writes nothing.
        if (hit === 'product') assert.equal(left, 'form', about);
        if (left === 'product') {
          await page.touchscreen.tap(x, y);
          await page.locator('.capture img').waitFor();
          await settled();
        }
        if (!isWritten) {
          assert.equal((await entries()).length, 0, about);
          await page.touchscreen.tap(x, y);
        }
        const written = await until(async () => {
          const all = await entries();
          assert.equal(all.length, 1, about);
          return all;
        });
        assert.equal(written.length, 1);
        assert.ok(
          written[0].analysis?.photo,
          `the photo went with it, ${about} ${JSON.stringify(written[0]).slice(0, 600)}`,
        );
        assert.ok(!written[0].items.some((i) => i.code));
        await until(async () => assert.equal(await page.locator('.product, .capture').count(), 0, about));
      }
    }
  });

await end();
