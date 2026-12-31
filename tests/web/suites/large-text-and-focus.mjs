// The smallest phone with the largest text, and the keyboard focus.

import assert from 'node:assert/strict';

import { MEALS } from '../lib/diary.mjs';
import { day, sleep } from '../lib/time.mjs';
import { engine, item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addPhotoEntry, settled, fresh, button, openWords, onAnotherPhone } = await start({
  beforeEach: 'startOver',
});

await test('focus never under the bar', async () => {
  for (let i = 0; i < 9; i++) await addPhotoEntry({ date: day(0), ...MEALS[1], time: `1${i}:05` });
  await fresh();
  const seen = [];
  for (let i = 0; i < 55; i++) {
    await page.keyboard.press(engine === 'webkit' ? 'Alt+Tab' : 'Tab');
    const look = () => page.evaluate(() => {
      const a = document.activeElement,
        b = document.querySelector('.bar');
      if (!a || a === document.body || b.contains(a)) return null;
      return { b: a.getBoundingClientRect().bottom, t: b.getBoundingClientRect().top, c: a.className };
    });
    let x = await look();
    // WebKit scrolls to it only after it has the focus.
    for (const end = Date.now() + 1000; x && x.b > x.t + 1 && Date.now() < end; x = await look()) await sleep(20);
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

await test('the day at 320 px and 210 %: its name is whole and nothing stands over anything', async () => {
  await addPhotoEntry({ date: day(-1), ...MEALS[1], time: '12:05' });
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (q) => {
    await q.route('**/css/app.css', async (r) => {
      const x = await r.fetch();
      r.fulfill({ response: x, body: (await x.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
    });
    for (const ago of [0, 1, 3]) {
      await q.goto('about:blank');
      await q.goto(`${network.url}/#/den/${day(-ago)}`);
      await q.locator('.left').waitFor();
      await settled(q);
      const found = await q.evaluate(() => {
        const title = document.querySelector('.day-title');
        const texts = [...title.querySelectorAll('h1, a')].map((one) => {
          const range = document.createRange();
          range.selectNodeContents(one);
          return one.matches('h1') ? range.getBoundingClientRect() : one.getBoundingClientRect();
        });
        const below = document.querySelector('.left').getBoundingClientRect();
        const isOver = (a, b) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
        const word = document.createRange();
        const name = title.querySelector('h1').firstChild;
        word.setStart(name, 0);
        word.setEnd(name, /^\S+/.exec(name.data)[0].length);
        return {
          over: [...texts, below].flatMap((one, i, all) => all.slice(i + 1).filter((other) => isOver(one, other))).length,
          outside: texts.filter(({ right }) => right > innerWidth).length,
          lines: new Set([...word.getClientRects()].map(({ top }) => Math.round(top))).size,
        };
      });
      assert.deepEqual(found, { over: 0, outside: 0, lines: 1 }, `${ago} days ago`);
    }
    // The way back of what was just written stays on the screen.
    await api('POST', '/meals', { key: newKey(), title: 'Hovězí guláš', items: [item('hovězí', 900, 1500, 160, 20, 40)], flags: [], portions: 5, cooked_grams: 1650 });
    await q.goto(`${network.url}/#/znovu`);
    await q.locator('.again-list .again', { hasText: 'guláš' }).click();
    await q.locator('.just-written .written').waitFor();
    await settled(q);
    for (const name of [/^Vrátit/, 'Jiné množství']) {
      const { x, width } = await q.locator('.just-written').getByRole('button', { name }).boundingBox();
      assert.ok(x >= 0 && x + width <= 320, `${name}: ${x} to ${x + width}`);
    }
  });
});

await test('large text: "tuku" stays right under its grams beside a long name', async () => {
  const { id } = await addEntry(0, '08:05', 'breakfast', 'Kaše', [item('ovesné vločky s medem a ořechy', 150, 280, 10, 40, 5, 6)]);
  await page.evaluate(() => { document.documentElement.style.fontSize = '210%'; });
  await page.evaluate((hash) => { location.hash = hash; }, `#/zaznam/${day()}/${id}`);
  await page.locator('.items-fat small').waitFor();
  const [all, under] = await page.locator('.items-fat').evaluate((side) => {
    const range = document.createRange();
    range.selectNodeContents(side.firstChild);
    return [range.getBoundingClientRect().bottom, side.querySelector('small').getBoundingClientRect().top];
  });
  assert.ok(Math.abs(under - all) < 12, `${under - all} px between them`);
});

await test('a sheet opens at its top: the heading and the way out can be seen', async () => {
  for (const [viewport, size] of [[{ width: 320, height: 568 }, '106.25%'], [{ width: 402, height: 874 }, '159%'], [{ width: 320, height: 568 }, '159%']]) {
    await onAnotherPhone({ viewport, serviceWorkers: 'block' }, async (q) => {
      await q.route('**/css/app.css', async (r) => {
        const x = await r.fetch();
        r.fulfill({ response: x, body: (await x.text()).replace('font-size: 106.25%', `font-size: ${size}`).replace('font: -apple-system-body;', '') });
      });
      await q.goto(`${network.url}/#/`);
      await settled(q);
      // While it rises too: the focus must not push it over the edge.
      const [scrolled, top] = await q.evaluate(async () => {
        [...document.querySelectorAll('.bar button')].find((one) => one.textContent === 'Jinak').click();
        const seen = [];
        for (const end = performance.now() + 500; performance.now() < end;) {
          await new Promise(requestAnimationFrame);
          const dialog = document.querySelector('dialog');
          if (dialog) seen.push([dialog.scrollTop, dialog.querySelector('.sheet-head').getBoundingClientRect().top]);
        }
        return [Math.max(...seen.map(([one]) => one)), Math.min(...seen.map(([, one]) => one))];
      });
      assert.deepEqual([scrolled, top >= 0], [0, true], `${viewport.width} px, ${size}: scrolled ${scrolled}, heading at ${top}`);
    });
  }
});

await end();
