// Products whose values are doubtful, of the prepared food, or cannot be judged.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, settled, button, link, text, typeCode } = await start();

await test('a doubt is said once', async () => {
  await typeCode('8590000000121');
  await page.locator('.doubts').waitFor();
  await settled();
  const x = await text('.product');
  assert.match(x, /Opatrně/);
  assert.ok(!/Některé hodnoty/.test(x));
  await button('nic z toho').click();
  await until(async () => {
    const x = await text('.product');
    assert.ok(!/Neví se|Některé hodnoty/.test(x));
    assert.match(x, /Opatrně/);
  });
});

await test('the doubted fat stands also in 100 g', async () => {
  await typeCode('8590000000121');
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(x, /tuky 0 g \(možná až 3,\d g\)/);
});

await test('prepared, a bowl of a known size', async () => {
  await typeCode('8590000000138');
  await page.locator('.doubts').waitFor();
  await settled();
  const x = await text('.product');
  assert.match(x, /po přípravě/);
  assert.match(x, /250 g/);
  assert.ok(!/balení/.test(x));
  assert.ok(!/Některé hodnoty/.test(x));
});

await test('prepared, nobody knows how much: the person types it, nothing is written before', async () => {
  const n = (await api('GET', '/days/' + day())).entries.length;
  await typeCode('8590000000152');
  await page.locator('.doubts').waitFor();
  await settled();
  assert.equal(await page.getByLabel('Kolik toho bylo').inputValue(), '');
  assert.equal(await page.locator('.amounts button').count(), 0);
  await button('Zapsat').click();
  await settled();
  assert.equal((await api('GET', '/days/' + day())).entries.length, n);
  await page.getByLabel('Kolik toho bylo').fill('200');
  await page.locator('.advice').waitFor();
  await until(() => assert.match(network.lastUrl, /amount=200/));
  await settled();
  await button('Zapsat').click();
  await until(async () => assert.equal((await api('GET', '/days/' + day())).entries.length, n + 1));
  const e = (await api('GET', '/days/' + day())).entries.find((e) => /po přípravě/.test(e.items[0].name));
  assert.equal(e.items[0].grams, 200);
});

await test('a doubt stands at the verdict', async () => {
  await typeCode('8590000000053');
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(x, /Opatrně|Radši ne/);
  assert.equal(await page.locator('.doubts').count(), 1);
});

await test('the same values for a serving and for 100 g: doubt, and still the fat of the 300 g', async () => {
  await typeCode('8590000000077');
  await page.locator('.doubts').waitFor();
  assert.match(await text('.doubts'), /Porce i 100 g mají stejné hodnoty/);
  assert.match(await text('.product'), /Opatrně[\s\S]*5 g tuku/);
});

await test('milk converted from kJ: the doubt is at the verdict, it can be written', async () => {
  await typeCode('8590000000183');
  await page.locator('.doubts').waitFor();
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(await text('.doubts'), /kJ/);
  assert.equal((x.match(/kJ/g) ?? []).length, 1);
  assert.ok(!/V pohodě/.test(x));
  const n = (await api('GET', '/days/' + day())).entries.length;
  await button('Zapsat').click();
  await until(async () => assert.equal((await api('GET', '/days/' + day())).entries.length, n + 1));
});

// The answer of the server changed on its way. A product that is known already:
// the app asks Open Food Facts only a few times a minute.
let change = (answer) => answer;

await page.route('**/api/barcodes/**', async (r) => {
  const x = await r.fetch();
  const j = await x.json();
  r.fulfill({ response: x, json: j.product ? change(j) : j });
});

await test('a doubted fat: both numbers, never green, no limit made up', async () => {
  change = (j) => ({
    ...j,
    most: null,
    product: {
      ...j.product,
      flags: [],
      flags_from: 'last',
      per_100: { ...j.product.per_100, fat: 0, fat_high: 3.2 },
      doubts: [{ code: 'more_energy', message: 'Energie je víc, než odpovídá živinám. Tuku může být až 3,2 g ve 100 g.' }],
    },
    item: { ...j.item, fat: 0, fat_high: 4.8 },
    verdict: {
      ...j.verdict,
      level: 'careful',
      reason: 'Nejvýš 5 g tuku. Některé hodnoty jsou pochybné, zkontroluj je podle obalu.',
      causes: ['doubt'],
    },
  });
  await typeCode('8590000000053');
  await page.locator('.doubts').waitFor();
  const x = await text('.product');
  assert.match(x, /0 g, možná až 5 g tuku/);
  assert.match(x, /Opatrně/);
  assert.ok(!/Vejde se|bez limitu|Nejvýš 0/.test(x));
  assert.ok(x.indexOf('Energie je víc') < x.indexOf('možná až'));
});

await test('no fat: no verdict and no Zapsat', async () => {
  change = (j) => ({
    ...j,
    item: null,
    verdict: null,
    after: null,
    most: null,
    message: 'V Open Food Facts chybí tuk. Doplň to podle obalu.',
    product: {
      ...j.product,
      missing: ['fat'],
      per_100: { ...j.product.per_100, fat: null, fat_high: null },
      doubts: [{ code: 'saturated_fat', message: 'Nasycených tuků je víc než všech tuků.' }],
    },
  });
  await typeCode('8590000000053');
  await link('Doplnit podle obalu').waitFor();
  assert.equal(await button('Zapsat').count(), 0);
  assert.match(await text('.product'), /Nasycených tuků je víc/);
});

await end();
