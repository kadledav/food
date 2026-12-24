// A finger that taps "Zapsat" of the photo form just when the product comes instead of it.

import assert from 'node:assert/strict';

import { codePhoto, slantedPhoto } from './barcode-pictures.mjs';
import { sleep, until } from './time.mjs';
import { BISCUITS } from './world.mjs';

/** `world` is what `start` gives. */
export function reflexes({ page, entries, wipe, settled, go, pickPhoto, formButton, throwAway }) {
  /** From the gallery: a meal from the camera has no form. */
  const photograph = async (file) => {
    await go('/');
    await pickPhoto(file);
  };

  /** Where "Zapsat" of the photo form stands: {x, y, width, height}. */
  const placeOfWrite = async () => {
    await photograph(codePhoto(null));
    await formButton('Zapsat').waitFor();
    await page.locator('.capture img').waitFor();
    await settled();
    const place = await formButton('Zapsat').boundingBox();
    await throwAway();
    return place;
  };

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

  /** Taps there so long after the photo was picked, and then until it is written; the barcode takes `share` of the width. */
  const tapAtAnyMoment = async (share, look = {}) => {
    const place = await placeOfWrite();
    for (const [turn, at] of [100, 200, 300, 450, 600, 800, 1100, 1600, 2000].entries()) {
      // Of three places in the button always other two.
      const places = [
        [0.5, 0.5],
        [0.5, 0.03],
        [0.15, 0.9],
      ].filter((_, index) => index !== turn % 3);
      for (const [dx, dy] of places) {
        await wipe();
        await photograph(slantedPhoto(BISCUITS, share, look));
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
  };

  return { photograph, placeOfWrite, outcome, tapAtAnyMoment };
}
