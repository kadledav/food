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

/**
 * What may stand there after a tap at any moment: 'written' is one entry with its
 * photo and no form any more, which could write it again; 'form' or 'product' is
 * something to tap, and nothing is written. Never an empty day, never both.
 */
const outcome = async (about, late = 500) => {
  // What comes late must not change it.
  await sleep(late);
  return until(async () => {
    await settled();
    assert.equal(await page.locator('.capture [aria-busy]').count(), 0, `${about}: still busy`);
    const all = await entries();
    const [form, product] = [await page.locator('.capture').count(), await page.locator('.product .advice').count()];
    assert.ok(all.length <= 1, `${about}: ${all.length} entries`);
    assert.equal(all.length + form + product, 1, `${about}: ${all.length} written, ${form} forms, ${product} products`);
    if (all.length === 0) return form ? 'form' : 'product';
    assert.ok(all[0].analysis?.photo && !all[0].items.some(({ code }) => code), `${about}: the photo went with it`);
    return 'written';
  });
};

await test('a tap on Zapsat at every step of the way to the product', async () => {
  /**
   * The steps are what a slow phone makes long: each time something is stored,
   * before and after it, and the change of the address. Storing takes long here,
   * so that what else goes on meanwhile overtakes it.
   */
  const tapAt = (step) => page.evaluate((wanted) => {
    window.steps = 0;
    window.tapped = false;
    const reached = () => {
      if (++window.steps !== wanted) return;
      const submit = document.querySelector('.capture .primary');
      if (!submit) return;
      window.tapped = true;
      if (submit.closest('[inert]')) return;
      submit.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
      submit.click();
    };
    const { put } = IDBObjectStore.prototype;
    IDBObjectStore.prototype.put = function (...values) {
      const request = put.apply(this, values);
      reached();
      return request;
    };
    const { set } = Object.getOwnPropertyDescriptor(IDBTransaction.prototype, 'oncomplete');
    Object.defineProperty(IDBTransaction.prototype, 'oncomplete', {
      set(then) {
        set.call(this, (event) => setTimeout(() => {
          if (this.mode === 'readwrite') reached();
          then(event);
          if (this.mode === 'readwrite') setTimeout(reached);
        }, 300));
      },
    });
    addEventListener('hashchange', reached);
  }, step);
  const after = [];
  for (let step = 1; ; step++) {
    await startOver();
    await tapAt(step);
    await pickPhoto(slantedPhoto(BISCUITS, 0.45));
    await until(async () => assert.ok(await page.evaluate(() => window.tapped) || (await page.locator('.advice').count()) > 0));
    if (!await page.evaluate(() => window.tapped)) break;
    after.push(await outcome(`step ${step}`, 2500));
  }
  // The first tap comes before the product is on its way.
  assert.equal(after[0], 'written');
  assert.ok(after.length >= 4, String(after));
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
        const taps = [];
        // A person sees what has happened and only then taps again: at most Rozebrat fotku and then Zapsat are left.
        do {
          await page.touchscreen.tap(x, y);
          taps.push(await outcome(`at ${at} ${dx}:${dy} after ${taps}`));
        } while (taps.at(-1) !== 'written' && taps.length < 4);
        assert.equal(taps.at(-1), 'written', `at ${at} ${dx}:${dy}: ${taps}`);
      }
    }
  });

await end();
