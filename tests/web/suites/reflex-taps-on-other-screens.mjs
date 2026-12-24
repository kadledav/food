// The place of "Zapsat" on other screens and with large text: no other way of writing gets under the finger.

import assert from 'node:assert/strict';

import { codePhoto, moduleOf } from '../lib/barcode-pictures.mjs';
import { start, BISCUITS } from '../lib/world.mjs';

const { browser, context, page, network, test, end, settled, go, startOver, button, dialogButton, noDialog } = await start();

const formButton = (name) => page.locator('.capture').getByRole('button', { name });
/** Throws the filled form of a meal away. */
const throwAway = async () => {
  await formButton('Zahodit').click();
  await dialogButton('Zahodit').click();
  await noDialog();
};
const share = (part, options = {}) => codePhoto(BISCUITS, { module: moduleOf(part), angle: 3, ...options });

for (const [w, h, font] of [
  [320, 568],
  [375, 667],
  [402, 874, '150%'],
  [320, 640, '150%'],
  [844, 390],
  [1200, 800],
])
  await test(`the place at ${w}x${h} ${font ?? ''}`, async () => {
    await startOver();
    await page.setViewportSize({ width: w, height: h });
    await go('/');
    if (font)
      await page.evaluate((f) => {
        document.documentElement.style.fontSize = f;
      }, font);
    const at = async (s) => {
      const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit').click()]);
      await ch.setFiles(share(s));
    };
    await at(0.2);
    await page.getByText('Na fotce je čárový kód').waitFor();
    await settled();
    const f = await formButton('Zapsat').boundingBox();
    await throwAway();
    await at(0.45);
    await page.locator('.advice').waitFor();
    const o = await button('Rozebrat fotku').boundingBox(),
      z = await button('Zapsat výrobek').boundingBox();
    const show = (r) => [r.x, r.y, r.width, r.height].map(Math.round).join(',');
    const cy = (f.y + Math.min(h, f.y + f.height)) / 2,
      cx = f.x + f.width / 2;
    assert.ok(!(z.x < f.x + f.width && z.x + z.width > f.x && z.y + z.height > f.y - 4), 'overlap');
    assert.ok(cx > o.x && cx < o.x + o.width && cy > o.y && cy < o.y + o.height, 'centre');
  });

await test('the place at 320 with large text, whatever the time says', async () => {
  for (const [w, h] of [
    [320, 640],
    [320, 568],
    [402, 874],
  ])
    for (const time of ['11:11', '20:08'])
      for (const note of ['', 'Dlouhá poznámka k jídlu, která se nevejde na jeden řádek a zabere víc místa.']) {
        const x = await browser.newContext({
          viewport: { width: w, height: h },
          hasTouch: true,
          isMobile: true,
          locale: 'cs-CZ',
          serviceWorkers: 'block',
          storageState: await context.storageState(),
        });
        const q = await x.newPage();
        try {
          await q.goto(network.url);
          await q.locator('.left').waitFor();
          const day = await q.evaluate(() => (document.documentElement.style.fontSize = '150%'));
          const pic = async (s) => {
            const [ch] = await Promise.all([q.waitForEvent('filechooser'), button('Vyfotit', {}, q).click()]);
            await ch.setFiles(codePhoto(BISCUITS, { module: (s * 1200) / 95 }));
          };
          await pic(0.2);
          await q.getByText('Na fotce je čárový kód').waitFor();
          if (note) await q.locator('#note').fill(note);
          await q.evaluate((t) => {
            const s = [...document.querySelectorAll('.capture *')].find(
              (e) => !e.children.length && /dnes \d/.test(e.textContent),
            );
            if (s) s.textContent = s.textContent.replace(/\d+:\d+/, t);
          }, time);
          await q.waitForTimeout(500);
          const f = await q.locator('.capture .primary').boundingBox();
          if (!note && w === 320 && h === 640 && time === '11:11');
          await q.locator('.capture').getByRole('button', { name: 'Zahodit' }).click();
          await q.locator('dialog').last().getByRole('button', { name: 'Zahodit' }).click();
          await q.waitForTimeout(300);
          await pic(0.45);
          await q.locator('.advice').waitFor();
          await q.waitForTimeout(300);
          const o = await button('Rozebrat fotku', {}, q).boundingBox(),
            z = await button('Zapsat výrobek', {}, q).boundingBox();
          const s = (r) => [r.x, r.y, r.width, r.height].map(Math.round).join();
          assert.ok(f.y + f.height <= h);
          assert.ok(f.x >= o.x - 1 && f.x + f.width <= o.x + o.width + 1, 'sides');
          const cy = f.y + f.height / 2;
          assert.ok(cy > o.y && cy < o.y + o.height);
          assert.ok(z.y + z.height <= f.y + 4, 'overlap');
          await button('Zahodit', {}, q).click();
        } finally {
          await x.close();
        }
      }
});

await end();
