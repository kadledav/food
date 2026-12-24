// A tap on "Zapsat" of the photo form at every step of the way to the product, on a slow phone.

import assert from 'node:assert/strict';

import { slantedPhoto } from '../lib/barcode-pictures.mjs';
import { reflexes } from '../lib/reflexes.mjs';
import { until } from '../lib/time.mjs';
import { BISCUITS, start } from '../lib/world.mjs';

const world = await start();
const { page, test, end, startOver, pickPhoto } = world;
const { outcome } = reflexes(world);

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

await end();
