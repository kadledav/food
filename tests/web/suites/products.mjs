// A product found by its barcode: what the screen says, and writing it.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, entries, settled, go, leaveBy, startOver, button, link, text, typeCode } = await start();

const last = async () => (await entries()).at(-1);
const count = async () => (await entries()).length;
const top = async (locator) => (await locator.boundingBox()).y;

await test('typed digits: the product with its amount, fat, verdict and credit', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(x, /Bílý jogurt/);
  assert.match(x, /celé balení/);
  assert.match(x, /Tuk se vejde/);
  assert.match(x, /Vejde se nejvýš asi \d+ g/);
  assert.match(x, /Open Food Facts/);
  assert.equal(await page.locator('.credit a').count(), 2);
  assert.match(await page.locator('.credit a').first().getAttribute('href'), /openfoodfacts\.org\/product\/8590000000015/);
});

await test('nothing of it: judged again by the server, green', async () => {
  await button('nic z toho').click();
  await until(async () => assert.match(await text('.advice'), /V pohodě/));
  assert.match(network.lastUrl, /flags=(&|$)/);
  assert.match(network.lastUrl, /amount=150/);
});

await test('half a package, then grams by hand', async () => {
  await button('75 g').click();
  await until(async () => assert.match(await text('.impact'), /2 g tuku/));
  await page.getByLabel('Jiné množství').fill('120');
  await until(() => assert.match(network.lastUrl, /amount=120/));
  await until(async () => assert.match(await text('.impact'), /4 g tuku/));
});

await test('written by one tap, taken back by another', async () => {
  const n = await count();
  await button('Zapsat').click();
  await page.locator('.just-written').getByText('Zapsáno').waitFor();
  const e = await until(async () => {
    assert.equal(await count(), n + 1);
    return last();
  });
  assert.equal(e.items[0].grams, 120);
  assert.equal(e.items[0].code, '8590000000015');
  assert.equal(e.items[0].source, 'open_food_facts');
  assert.deepEqual(e.flags, []);
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
  await button('Vrátit').click();
  await until(async () => assert.equal(await count(), n));
});

await test('Zpět leaves nothing behind when there is no photo', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  await link('Zpět').click();
  await page.locator('.left').waitFor();
  await settled();
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('only the flags are unknown: a question, not a warning', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  await settled();
  const x = await text('.product');
  assert.match(x, /Tuk se vejde/);
  assert.ok(!/Opatrně|Neví se/.test(x));
  assert.match(x, /Vejde se nejvýš asi 500 g\./);
  assert.ok((await top(page.locator('.advice'))) < (await top(button('nic z toho'))));
  assert.ok((await top(button('nic z toho'))) < (await top(page.locator('.impact'))));
  const last = await button('nadýmavé').boundingBox(),
    bar = await page.locator('.bar').boundingBox();
  assert.ok(last.y + last.height <= bar.y);
});

await test('settled by the categories of the product: nothing is asked, but it can be changed', async () => {
  await typeCode('8590000000190');
  await page.getByText('Nic smaženého, tučného ani ostrého, podle údajů o výrobku').waitFor();
  assert.doesNotMatch(await text('.product'), /Je v tom něco/);
  await button('Změnit', { exact: true }).click();
  await button('smetana').click();
  await until(async () => assert.match(await text('.advice'), /Opatrně/));
  await button('Zapsat', { exact: true }).click();
  const [entry] = await until(async () => {
    const all = await entries();
    assert.equal(all.length, 1);
    return all;
  });
  assert.deepEqual(entry.flags, ['cream']);
  // What the person said counts more than the categories.
  await typeCode('8590000000190');
  await page.getByText('Je v tom smetana, jako minule').waitFor();
  await link('Zpět').click();
  await api('DELETE', `/entries/${entry.id}`);
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
});

await test('back on the day the row says the same', async () => {
  network.down = true;
  await typeCode('8590000000022');
  await page.getByText('Čeká na signál').waitFor();
  network.clear();
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await page.locator('.advice').waitFor();
  await link('Zpět').click();
  await page.getByText('Načtené kódy').waitFor();
  const x = await text('.meals');
  assert.match(x, /Ještě nezapsané, vyber, kolik/);
  assert.ok(!/Opatrně/.test(x));
  await page.locator('.meals .meal').first().click();
  await page.locator('.advice').waitFor();
});

await test('too much: a warning, the chips do not jump; the rounded amount fits', async () => {
  const before = await page.locator('.product').evaluate((e) => [...e.children].map((x) => x.className));
  await button('400 g').click();
  await until(async () => assert.match(await text('.advice'), /Radši ne/));
  assert.deepEqual(await page.locator('.product').evaluate((e) => [...e.children].map((x) => x.className)), before);
  assert.match(await text('.product'), /nejvýš asi 60 g/);
  await button('Vzít tolik').click();
  await until(async () => assert.match(await text('.advice'), /Opatrně.*z 15 g/s));
  assert.match(network.lastUrl, /amount=60/);
  await button('Zahodit').click();
});

await test('nothing of it: the real verdict in its place', async () => {
  await typeCode('8590000000015');
  await button('nic z toho').click();
  await until(async () => assert.match(await text('.advice'), /V pohodě/));
  assert.ok((await top(button('nic z toho'))) < (await top(page.locator('.impact'))));
});

await test('a wrong number is said at once, nothing is asked', async () => {
  network.seen = [];
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill('8590000000016');
  await button('Najít').click();
  await page.getByText('Tohle číslo nesedí').waitFor();
  assert.ok(!network.seen.some((s) => /barcodes/.test(s)));
  await button('Zrušit').click();
});

await test('millilitres', async () => {
  await typeCode('8590000000039');
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(x, /500 ml/);
  assert.ok(!/500 g/.test(x));
  await button('250 ml').click();
  await until(() => assert.match(network.lastUrl, /amount=250/));
  await leaveBy(button('Zapsat'));
  const e = await until(async () => {
    const e = await last();
    assert.equal(e.items[0].unit, 'ml');
    return e;
  });
  await go(`/zaznam/${day()}/${e.id}`);
  const y = await text('.entry');
  assert.match(y, /250 ml.*Open Food Facts/);
  assert.match(y, /Hodnoty jsou podle obalu/);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  assert.match(await text('.item-edit'), /ml/);
  await page.getByLabel('Mililitry').fill('300');
  await button('Uložit').click();
  await until(async () => {
    const f = await api('GET', '/entries/' + e.id);
    assert.equal(f.items[0].grams, 300);
    assert.equal(f.items[0].unit, 'ml');
    assert.equal(f.items[0].source, 'open_food_facts');
  });
  await page.locator('.entry').waitFor();
});

await startOver();

await test('two taps on Zapsat write it once', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  const n = await count();
  await button('Zapsat').dblclick();
  await page.locator('.left').waitFor();
  await sleep(1500);
  assert.equal(await count(), n + 1);
});

await test('another day without a time: it asks when', async () => {
  await go('/den/' + day(-1));
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill('8590000000015');
  await button('Najít').click();
  await page.locator('.advice').waitFor();
  await button('Zapsat').click();
  await page.locator('#when-meal').selectOption('lunch');
  await button('Uložit').click();
  await page.getByText('Zapsáno').waitFor();
  const e = await until(async () => {
    const e = (await api('GET', '/days/' + day(-1))).entries;
    assert.equal(e.length, 1);
    return e;
  });
  assert.equal(e[0].meal, 'lunch');
  assert.match(page.url(), /#\/den\//);
});

await end();
