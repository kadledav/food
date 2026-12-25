// The numbers and the verdict belong to the amount that is shown.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { BISCUITS, item, newKey, start, YOGURT } from '../lib/world.mjs';

const { page, network, test, end, api, entries, wipe, settled, fresh, button, link, text, typeCode, openProduct } = await start({
  beforeEach: 'startOver',
});

const own = () => page.locator('#product-amount');
const words = /Tuk se vejde|V pohodě|Opatrně|Radši ne/;

await test('two decimals are judged and written as shown', async () => {
  await openProduct(BISCUITS);
  await own().fill('200,55');
  await until(async () => assert.match(await text('.product'), /Radši ne/));
  assert.match(await text('.impact'), /48 g tuku/);
  await own().blur();
  assert.equal(await own().inputValue(), '200,6');
  assert.match(network.lastUrl, /amount=200\.6/);
  await button('Zapsat').click();
  const e = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.equal(e.items[0].grams, 200.6);
  await api('DELETE', '/entries/' + e.id);
});

await test('the amount may come with the unit of the product', async () => {
  const says = async (words, amount) => {
    await own().fill('');
    await page.keyboard.insertText(words);
    await until(() => assert.ok(new URL(network.lastUrl, 'http://x').searchParams.get('amount') === String(amount), network.lastUrl));
    await own().blur();
    assert.equal(await own().inputValue(), String(amount));
  };
  await openProduct(BISCUITS);
  await says('120 g', 120);
  await says('90 gramů', 90);
  // Another unit is no amount.
  await own().fill('75 ml');
  await settled();
  await button('Zapsat', { exact: true }).click();
  assert.deepEqual(await entries(), []);
  assert.match(network.lastUrl, /amount=90(&|$)/);
  await openProduct('8590000000183');
  await says('330 ml', 330);
});

await test('until the answer comes no verdict is shown, the numbers are of the new amount', async () => {
  await openProduct(BISCUITS);
  network.rule('GET', /barcodes.*amount=200/, 'slow', 9, 1500);
  await button('200 g').click();
  await settled();
  let x = await text('.product');
  assert.match(x, /Počítám…/);
  assert.ok(!words.test(x), x);
  assert.match(await text('.impact'), /48 g tuku/);
  await until(async () => assert.match(await text('.advice'), /Radši ne/));
});

await test('a late answer for something older is thrown away', async () => {
  await openProduct(BISCUITS);
  network.rule('GET', /barcodes.*amount=400/, 'slow', 9, 1200);
  await button('400 g').click();
  await settled();
  await button('25 g').click();
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde/), 900);
  const seen = [];
  for (let i = 0; i < 18; i++) {
    seen.push(await text('.product'));
    await settled();
  }
  assert.ok(seen.every((x) => /6 g tuku/.test(x) && !/Radši ne/.test(x)));
});

await test('flags changed: the same rule', async () => {
  await openProduct(BISCUITS);
  network.rule('GET', /flags=/, 'slow', 9, 1200);
  await button('smažené').click();
  await settled();
  assert.ok(!words.test(await text('.product')));
  await until(async () => assert.match(await text('.product'), /Opatrně|Radši ne/));
});

await test('a refused amount says so, and is not written', async () => {
  await openProduct(BISCUITS);
  await own().fill('6000');
  await until(async () => assert.match(await text('.product'), /Nejvýš 5 000 g/));
  const x = await text('.product');
  assert.ok(!words.test(x));
  await button('Zapsat').click();
  await settled();
  assert.equal((await entries()).length, 0);
  assert.equal(await page.locator('.unloaded').count(), 0);
  await own().fill('25');
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde/));
});

await test('without a signal another amount is counted from 100 g', async () => {
  await openProduct(BISCUITS);
  await own().fill('1');
  await until(async () => assert.match(network.lastUrl, /amount=1(&|$)/));
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde/));
  network.down = true;
  await own().fill('1000');
  await until(async () => assert.match(await text('.product'), /Posouzení přijde se signálem/));
  const x = await text('.product');
  assert.match(x, /240 g tuku/);
  assert.ok(!words.test(x));
  await button('Zapsat').click();
  await page.locator('.just-written').getByText('Máslové').waitFor();
  assert.match(await text('.day'), /přes|1.?\d\d\d/);
  network.down = false;
  const e = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  }, 40000);
  assert.equal(e.totals.fat, 240);
  await api('DELETE', '/entries/' + e.id);
});

await test('another day without a signal: no verdict and nothing about the other day', async () => {
  await openProduct(BISCUITS);
  network.down = true;
  await button('Změnit čas').click();
  await page.locator('#when-date').fill(day(-1));
  await page
    .locator('dialog')
    .getByRole('button', { name: /Uložit|Hotovo|Použít|Změnit/ })
    .click();
  await until(async () => assert.match(await text('.product'), /Posouzení přijde se signálem/));
  const x = await text('.product');
  assert.ok(!words.test(x));
  assert.ok(!/zbude|Vejde se nejvýš/.test(x));
  assert.match(x, /6 g tuku/);
  network.down = false;
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await until(async () => assert.match(await text('.product'), /ten den/), 20000);
  assert.match(await text('.advice'), words);
});

await test('time changed while it is being looked up: it holds', async () => {
  network.rule('GET', /barcodes\/8590000000015/, 'slow', 1, 2500);
  await typeCode('8590000000015');
  await button('Změnit čas').waitFor();
  await settled();
  await button('Změnit čas').click();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-time').fill('08:05');
  await page
    .locator('dialog')
    .getByRole('button', { name: /Uložit|Hotovo|Použít|Změnit/ })
    .click();
  await page.locator('.advice').waitFor();
  await sleep(2600);
  assert.match(await text('.answer-top'), /včera|08:05|8:05/i);
  assert.match(await text('.product'), /ten den/);
  await button('Zapsat').click();
  const e = await until(async () => {
    const l = await entries(-1);
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.equal(e.time, '08:05');
});

await test('another amount gives up the judgement asked for before', async () => {
  await typeCode(YOGURT);
  await page.locator('.advice').waitFor();
  await settled();
  const gone = [];
  const f = (r) => /barcodes/.test(r.url()) && gone.push(new URL(r.url()).searchParams.get('amount'));
  page.on('requestfailed', f);
  network.rule('GET', /amount=100/, 'hold', 1);
  await page.locator('#product-amount').fill('100');
  await sleep(1000);
  const s = Date.now();
  await page.locator('#product-amount').fill('300');
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde|Opatrně|Radši/));
  assert.ok(Date.now() - s < 3500);
  assert.ok(gone.includes('100'));
  page.off('requestfailed', f);
});

await test('the chosen amount survives the way to the package form and a reload', async () => {
  await openProduct(BISCUITS);
  await button('200 g').click();
  await until(async () => assert.match(await text('.advice'), /Radši ne/));
  await link('Opravit podle obalu').click();
  await page.getByLabel('Název').waitFor();
  await link('Zpět').click();
  await page.locator('.advice').waitFor();
  assert.equal(await page.locator('#product-amount').inputValue(), '200');
  await page.reload();
  await page.locator('.advice').waitFor();
  assert.equal(await page.locator('#product-amount').inputValue(), '200');
  await link('Zpět').click();
});

await test('nothing left of the day or the meal: no offer; g left: an offer', async () => {
  const now = new Date(),
    time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
  const eat = (fat, at, meal) =>
    api('POST', '/entries', {
      key: newKey(),
      date: day(),
      time: at,
      ...(meal && { meal }),
      title: 'Jídlo',
      items: [item('jídlo', 300, 500, 10, 10, fat)],
    });
  await eat(49, '00:05', 'late_snack');
  await openProduct(YOGURT);
  await until(async () => assert.match(await text('.product'), /Vejde se nejvýš/));
  await link('Zpět').click();
  await eat(10, '00:05', 'late_snack');
  await openProduct(YOGURT);
  const x = await text('.product');
  assert.ok(!/Vejde se nejvýš|Vzít tolik/.test(x));
  await link('Zpět').click();
  await wipe();
  await eat(16, time);
  await openProduct(YOGURT);
  assert.ok(!/Vejde se nejvýš|Vzít tolik/.test(await text('.product')));
  await link('Zpět').click();
});

await test('sentences', async () => {
  await openProduct(YOGURT);
  await page.getByLabel('Jiné množství').fill('');
  await sleep(700);
  let x = await text('.product');
  assert.match(await text('#product-most'), /Napiš, kolik to bude/);
  assert.equal(await page.locator('.product .verdict.missing').count(), 0);
  await button('Zapsat').click();
  assert.equal(await page.evaluate(() => document.activeElement.id), 'product-amount');
  assert.equal((await entries()).length, 0);
  await page.getByLabel('Jiné množství').fill('500');
  await until(async () => assert.match(await text('.advice'), /15 g/));
  x = await text('.advice');
  assert.ok(!/(^|\s)(až|asi)\s/i.test(x));
  // What is known about it is a sentence, asked again only when it is to be changed.
  if (await button('Změnit', { exact: true }).count()) await button('Změnit', { exact: true }).click();
  assert.equal((await page.locator('.product [data-focus^=flag-]').allInnerTexts())[0].replace(/\u00a0/g, ' '), 'nic z toho');
  await link('Opravit podle obalu').click();
  await page.getByLabel('Název').waitFor();
  await link('Zpět').click();
  // The form is left by a step back in the history; it must not meet the next step.
  await page.locator('.advice').waitFor();
  await page.setViewportSize({ width: 320, height: 640 });
  await typeCode('8590000009995');
  await link('Opsat z obalu')
    .waitFor()
    .catch(() => {});
  const cut = await page.evaluate(() => {
    document.documentElement.style.fontSize = '200%';
    const n = document.querySelector('.product h1').firstChild,
      s = n.data,
      r = document.createRange();
    const top = (i) => {
      r.setStart(n, i);
      r.setEnd(n, i + 1);
      return Math.round(r.getBoundingClientRect().top);
    };
    let bad = [];
    for (let i = 1; i < s.length; i++) if (/\d/.test(s[i]) && /\d/.test(s[i - 1]) && top(i) !== top(i - 1)) bad.push(i);
    return { s, bad };
  });
  assert.deepEqual(cut.bad, []);
  await page.setViewportSize({ width: 402, height: 874 });
  await fresh();
});

await end();
