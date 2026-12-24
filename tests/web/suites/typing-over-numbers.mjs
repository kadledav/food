// A tap into a filled number rewrites it, another one corrects it.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { start, engine, item, newKey } from '../lib/world.mjs';

const { page, test, end, api, entries, wipe, settled, go, button, link, text } = await start();

const blur = () => page.evaluate(() => document.activeElement.blur());

const mod = process.platform === 'darwin' ? 'Meta' : 'Control';

async function ways(f, first) {
  const put = async (v) => {
    await blur();
    await f.evaluate((e, v) => {
      e.value = v;
    }, v);
  };
  for (const how of ['tap', 'slow', 'click', 'slow click', 'focus', 'tab', 'label']) {
    await put(first);
    if (how === 'tap') await f.tap();
    else if (how === 'slow') {
      const r = await f.boundingBox();
      await f.dispatchEvent('pointerdown');
      await settled();
      await page.touchscreen.tap(r.x + 4, r.y + r.height / 2);
    } else if (how === 'click') await f.click();
    else if (how === 'slow click') await f.click({ delay: 350 });
    else if (how === 'focus') await f.focus();
    else if (how === 'tab') {
      await f.focus();
      await page.keyboard.press('Shift+Tab');
      await page.keyboard.press('Tab');
    } else await f.evaluate((e) => (e.labels[0] ?? e).click());
    if (how === 'label' && !(await f.evaluate((e) => document.activeElement === e))) await f.tap();
    await settled();
    await page.keyboard.type('7');
    await page.keyboard.type('5');
    assert.equal(await f.inputValue(), '75', how);
  }
  // the selection lost by the browser, the caret in front
  for (const [keys, want] of [
    [['7', '5'], '75'],
    [['6', '5', ',', '4'], '65,4'],
    [['Backspace', '8'], '8'],
    [['Delete', '8'], '8'],
    [[',', '5'], ',5'],
  ]) {
    await put(first);
    await f.tap();
    await settled();
    await f.evaluate((e) => e.setSelectionRange(0, 0));
    for (const k of keys) await page.keyboard.press(k === 'Backspace' || k === 'Delete' ? k : k);
    assert.equal(await f.inputValue(), want, keys.join());
  }
  // deleting is said to the page
  await put(first);
  await f.tap();
  await f.evaluate((e) => {
    e.setSelectionRange(0, 0);
    window.__in = 0;
    e.addEventListener(
      'input',
      () => {
        window.__in++;
      },
      { once: true },
    );
  });
  await page.keyboard.press('Backspace');
  assert.deepEqual([await f.inputValue(), await page.evaluate(() => window.__in)], ['', 1]);
  // paste, with the selection and without
  for (const lost of [false, true]) {
    await put('88');
    await f.focus();
    await page.keyboard.press(mod + '+c');
    await put(first);
    await f.tap();
    await settled();
    if (lost) await f.evaluate((e) => e.setSelectionRange(0, 0));
    await page.keyboard.press(mod + '+v');
    assert.equal(await f.inputValue(), '88', 'paste ' + lost);
  }
  // the second tap places the caret and corrects one digit
  await put(first);
  await f.tap();
  await settled();
  const r = await f.boundingBox();
  await f.tap({ position: { x: r.width - 6, y: r.height / 2 } });
  await settled();
  const sel = await f.evaluate((e) => [e.selectionStart, e.selectionEnd]);
  if (engine === 'webkit') assert.equal(sel[0], sel[1], 'the second tap selects nothing: ' + sel);
  await f.evaluate((e) => e.setSelectionRange(e.value.length, e.value.length));
  await page.keyboard.press('Backspace');
  await page.keyboard.press('1');
  assert.equal(await f.inputValue(), first.slice(0, -1) + '1');
  // and so do the arrows
  await put(first);
  await f.focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Backspace');
  assert.equal(await f.inputValue(), first.slice(0, -1), 'arrow');
}

await test('the amount of a product', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill('8590000000015');
  await button('Najít').click();
  await page.locator('.advice').waitFor();
  const f = page.locator('#product-amount');
  await ways(f, '150');
  await blur();
  await f.fill('150');
  await blur();
  await sleep(800);
  await f.tap();
  await page.keyboard.type('75');
  assert.equal(await f.inputValue(), '75');
  await until(async () => assert.match(await text('.impact'), /^2 g tuku/));
  await link('Zpět').click();
});

await test('grams and values of an entry', async () => {
  const e = await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: '08:00',
    title: 'Kaše',
    items: [item('kaše', 150, 195, 4, 42, 0.5)],
  });
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  const g = page.getByLabel('Gramy');
  await g.waitFor();
  await ways(g, '150');
  await button('Hodnoty').click();
  await ways(page.getByLabel('Tuky (g)'), '12,5');
  await page.reload();
  await page.getByLabel('Gramy').waitFor();
  await page.getByLabel('Gramy').tap();
  await page.keyboard.type('300');
  await button('Uložit').click();
  await until(async () => assert.equal((await entries())[0].totals.kcal, 390));
  await wipe();
});

await test('weight, goal, limits, hand', async () => {
  await settled();
  await page.goto('about:blank');
  await go('/cil');
  await page.getByText('Zhubnout').first().click();
  await page.locator('#height').waitFor();
  await ways(page.locator('#height'), '180');
  await page.locator('#born').fill('1985');
  await ways(page.locator('#born'), '1985');
  await page.goto('about:blank');
  await go('/nastaveni');
  await page.locator('#limit-day').waitFor();
  assert.equal(await page.locator('#limit-day').inputValue(), '50');
  await ways(page.locator('#limit-day'), '50');
  await ways(page.locator('#hand'), '18');
});

await test('a field that the page has entered itself: the first tap rewrites', async () => {
  await page.goto('about:blank');
  await go('/prehled');
  {
    await button('Zapsat váhu').click();
    await page.locator('#weight').fill('65,4');
    await page.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
    await until(async () => assert.equal(await page.locator('dialog').count(), 0));
  }
  await page.getByText('Všechna vážení').click();
  await page.locator('details').getByRole('button').first().click();
  const f = page.locator('#weight');
  await f.waitFor();
  assert.equal(await f.inputValue(), '65,4');
  await settled();
  await f.tap();
  await settled();
  await page.keyboard.type('66');
  assert.equal(await f.inputValue(), '66');
});

await end();
