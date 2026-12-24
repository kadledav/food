// The smallest phone with the largest text, and the keyboard focus.

import assert from 'node:assert/strict';

import { MEALS } from '../lib/diary.mjs';
import { day } from '../lib/time.mjs';
import { engine, start } from '../lib/world.mjs';

const { page, network, test, end, addPhotoEntry, settled, fresh, button, openWords, onAnotherPhone } = await start({
  beforeEach: 'startOver',
});

await test('focus never under the bar', async () => {
  for (let i = 0; i < 9; i++) await addPhotoEntry({ date: day(0), ...MEALS[1], time: `1${i}:05` });
  await fresh();
  const seen = [];
  for (let i = 0; i < 55; i++) {
    await page.keyboard.press(engine === 'webkit' ? 'Alt+Tab' : 'Tab');
    const x = await page.evaluate(() => {
      const a = document.activeElement,
        b = document.querySelector('.bar');
      if (!a || a === document.body || b.contains(a)) return null;
      return { b: a.getBoundingClientRect().bottom, t: b.getBoundingClientRect().top, c: a.className };
    });
    if (x) seen.push(x);
  }
  const bad = seen.filter((x) => x.b > x.t + 1);
  assert.equal(bad.length, 0);
  assert(seen.some((x) => x.c === 'meal'));
});

await test('settings at 320 px and 210 %', async () => {
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (q) => {
    await q.route('**/css/app.css', async (r) => {
      const x = await r.fetch();
      r.fulfill({
        response: x,
        body: (await x.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', ''),
      });
    });
    for (const [n, go] of [
      ['nastaveni', null],
      ['', null],
      [
        'when',
        async () => {
          await openWords('Nové jídlo', 'x', q);
          await button('Změnit čas', {}, q).click();
        },
      ],
    ]) {
      if (n !== 'when') await q.goto(network.url + '/#/' + n);
      await settled();
      if (go) await go();
      const w = await q.evaluate(() => {
        const out = [];
        for (const e of document.querySelectorAll('main *, dialog *')) {
          if (e.closest('.strip')) continue;
          const r = e.getBoundingClientRect();
          if (r.width && r.right > 321 && !e.closest('svg')) out.push(e.tagName + '.' + e.className);
        }
        return [document.documentElement.scrollWidth, out.slice(0, 5)];
      });
      assert(w[0] <= 320 && w[1].length === 0);
    }
  });
});

await end();
