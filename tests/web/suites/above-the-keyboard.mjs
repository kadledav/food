// "Zapsat" and the field stay above the keyboard of the phone.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { sleep, until } from '../lib/time.mjs';
import { BISCUITS, start } from '../lib/world.mjs';

const { page, test, end, entries, wipe, settled, go, fresh, button, link, choosePhoto, typeCode } = await start();

await test('Zapsat stays above the keyboard', async () => {
  const keyboard = (h, top = 0) =>
    page.evaluate(
      async ([h, top]) => {
        const v = visualViewport;
        Object.defineProperty(v, 'height', { configurable: true, get: () => innerHeight - h });
        Object.defineProperty(v, 'offsetTop', { configurable: true, get: () => top });
        v.dispatchEvent(new Event('resize'));
        await new Promise((r) => setTimeout(r, 500));
        const box = (e) => {
          const r = e.getBoundingClientRect();
          return [Math.round(r.top), Math.round(r.bottom)];
        };
        const w = [...document.querySelectorAll('.bar button')].find((e) => /Zapsat|Uložit/.test(e.textContent));
        const at = w.getBoundingClientRect();
        return {
          end: innerHeight - h + top,
          field: box(document.activeElement),
          write: box(w),
          bar: box(document.querySelector('.bar')),
          hit: w.contains(document.elementFromPoint(at.left + at.width / 2, at.top + at.height / 2)),
        };
      },
      [h, top],
    );
  const check = (r) => {
    assert.ok(r.write[1] <= r.end, 'the button is covered');
    assert.ok(r.field[1] <= r.bar[0], 'the field is behind the bar');
    assert.ok(r.field[0] >= 0 && r.hit);
  };
  for (const [w, h] of [
    [402, 874],
    [375, 667],
    [320, 568],
  ]) {
    await page.setViewportSize({ width: w, height: h });
    await go('/');
    await choosePhoto(codePhoto(BISCUITS));
    await page.locator('.advice').waitFor();
    await settled();
    await page.locator('#product-amount').tap();
    check(await keyboard(w === 320 ? 253 : 336));
    if (w === 402);
    check(await keyboard(w === 320 ? 253 : 336, 60));
    await keyboard(0);
    const bar = await page.locator('.bar').boundingBox();
    assert.ok(Math.abs(bar.y + bar.height - h) < 1);
    assert.equal(await button('Rozebrat fotku').isVisible(), true);
    await page.locator('#product-amount').fill('30');
    await sleep(800);
    await page.locator('#product-amount').tap();
    check(await keyboard(w === 320 ? 253 : 336));
    await button('Zapsat výrobek').click();
    await until(async () => assert.equal((await entries()).length, 1));
    await wipe();
    await fresh();
  }
  await page.setViewportSize({ width: 402, height: 874 });
  await typeCode('8590000000046');
  await link('Doplnit podle obalu').click();
  await page.getByLabel('Vláknina (g)').tap();
  check(await keyboard(336));
});

await end();
