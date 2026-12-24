// The code means something else by the time the product is written.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { newKey, start, YOGURT } from '../lib/world.mjs';

const { page, network, test, end, api, entries, wipe, settled, go, leaveBy, startOver, button, link, text, typeCode, openProduct } =
  await start();

/** Which entries the page wanted to delete. */
const deletions = [];
page.on('request', (request) => { if (request.method() === 'DELETE') deletions.push(request.url()); });

await test('another product meanwhile: nothing is written until the person says so again', async () => {
  const n = (await entries()).length;
  let bodies = [];
  await page.route('**/api/entries', async (r) => {
    if (r.request().method() !== 'POST') return r.fallback();
    bodies.push(r.request().postDataJSON());
    if (bodies.length === 1)
      return r.fulfill({
        status: 409,
        json: {
          code: 'other_product',
          message: 'Tenhle kód teď znamená něco jiného. Podívej se, než to zapíšeš.',
          item: {
            name: 'Můj jogurt',
            grams: 150,
            kcal: 90,
            protein: 6,
            carbs: 7,
            fat: 3,
            fat_high: 3,
            fiber: 0,
            source: 'own_food',
            code: '8590000000015',
          },
        },
      });
    return r.fallback();
  });
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  await api('POST', '/foods', {
    name: 'Můj jogurt',
    per_100: { kcal: 60, protein: 4, carbs: 5, fat: 2, fat_high: 2, fiber: 0 },
    unit: 'g',
    flags: [],
    codes: ['8590000000015'],
  });
  await button('Zapsat').click();
  await button('Ukázat výrobek').waitFor();
  assert.equal((await entries()).length, n);
  await sleep(1500);
  assert.equal(bodies.length, 1);
  assert.equal(bodies[0].items[0].source, 'open_food_facts');
  await button('Ukázat výrobek').click();
  await page.locator('.advice').waitFor();
  assert.match(await text('.product h1'), /Můj jogurt/);
  await button('Zapsat').click();
  await until(async () => assert.equal((await entries()).length, n + 1));
  assert.equal(bodies.length, 2);
  assert.equal(bodies[1].key, bodies[0].key);
  assert.equal(bodies[1].items[0].source, 'own_food');
  // The server has it before the day is drawn again.
  await until(async () => assert.doesNotMatch(await text('.meals'), /Čeká na odeslání/));
});

await test('what was only shown again is no meal to delete, and nothing breaks the day', async () => {
  // A deletion waits for a few seconds before it is sent.
  await go('/');
  await sleep(8000);
  assert.deepEqual(deletions, []);
  await page.locator('.meals').waitFor();
  assert.doesNotMatch(await text(), /odmítl|nastala chyba/);
});
/** Puts jobs into the phone as an older version of the app has left them. */
const leaveInPhone = (left) => page.evaluate((all) => new Promise((resolve, reject) => {
  const opening = indexedDB.open('food');
  opening.onerror = () => reject(opening.error);
  opening.onsuccess = () => {
    const store = opening.result.transaction(opening.result.objectStoreNames[0], 'readwrite').objectStore(opening.result.objectStoreNames[0]);
    for (const job of all) store.put(job);
    store.transaction.oncomplete = () => { opening.result.close(); resolve(); };
  };
}), left);
await test('a deletion of nothing left by an older version goes away, and one without a name has a plain word', async () => {
  const { user } = await api('GET', '/session');
  const refused = { user: user.id, created: Date.now(), kind: 'takeback', state: 'refused', problem: 'Server požadavek odmítl (400).', tried: true, small: null, large: null, what: { kind: 'meal' } };
  await leaveInPhone([{ ...refused, key: newKey(), entry: { revision: null } }, { ...refused, key: newKey(), entry: { id: 999999, revision: null } }]);
  await page.reload();
  await page.locator('.meal.queued').first().waitFor();
  assert.equal(await page.locator('.meal.queued').count(), 1);
  assert.match(await text('.meal.queued'), /^Jídlo \| Server požadavek odmítl/);
});

await startOver();

await test('amount and flags survive 409 other_product', async () => {
  await openProduct(YOGURT);
  await page.getByLabel('Jiné množství').fill('120');
  await button('smažené').click();
  await until(() => assert.match(network.lastUrl, /fried/));
  await settled();
  await api('POST', '/foods', {
    name: 'Můj jogurt',
    per_100: { kcal: 60, protein: 4, carbs: 5, fat: 2, fat_high: 2, fiber: 0 },
    unit: 'g',
    flags: null,
    codes: [YOGURT],
  });
  await button('Zapsat').click();
  await button('Ukázat výrobek').click();
  await until(async () => assert.match(await text('.product h1'), /Můj jogurt/));
  await page.locator('.advice').waitFor();
  assert.equal(await page.locator('#product-amount').inputValue(), '120');
  await until(async () => assert.match(await text('.impact'), /2 g tuku/));
  await button('Zapsat').click();
  const e = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.equal(e.items[0].grams, 120);
  assert.deepEqual(e.flags, ['fried']);
  await wipe();
});

await startOver();

await startOver();

await test('409 of the server itself: shown again, written once after a tap', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  await api('POST', '/foods', {
    name: 'Můj jogurt',
    per_100: { kcal: 60, protein: 4, carbs: 5, fat: 2, fat_high: 2, fiber: 0 },
    unit: 'g',
    flags: [],
    codes: ['8590000000015'],
  });
  await button('Zapsat').click();
  await button('Ukázat výrobek').waitFor();
  assert.equal((await entries()).length, 0);
  await button('Ukázat výrobek').click();
  await until(async () => assert.match(await text('.product h1'), /Můj jogurt/));
  await page.locator('.advice').waitFor();
  await button('Zapsat').click();
  await until(async () => assert.equal((await entries()).length, 1));
  assert.equal((await entries())[0].items[0].source, 'own_food');
});
await test('millilitres, source and code live through the editor, a copy and an own meal', async () => {
  const ml = '8590000000039';
  await typeCode(ml);
  await page.locator('.advice').waitFor();
  const n = (await entries()).length;
  await leaveBy(button('Zapsat'));
  await until(async () => assert.equal((await entries()).length, n + 1));
  const e = (await entries()).find((e) => e.items[0].code === ml);
  assert.equal(e.items[0].unit, 'ml');
  const same = (i) => assert.deepEqual([i.unit, i.source, i.code], [e.items[0].unit, e.items[0].source, e.items[0].code]);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  await page.locator('.item-grams input, input[id*=grams]').first().waitFor();
  const x = await text('main');
  assert.match(x, /ml/);
  await page.getByLabel('Název').first().fill('Pití');
  await leaveBy(button('Uložit'));
  await until(async () => assert.equal((await entries()).find((y) => y.id === e.id).title, 'Pití'));
  same((await entries()).find((y) => y.id === e.id).items[0]);
  const copy = await api('POST', `/entries/${e.id}/copy`, { key: newKey(), date: day(-1), time: '12:00', meal: 'lunch' });
  same(copy.items[0]);
  await go(`/zaznam/${day(-1)}/${copy.id}`);
  await page.locator('.entry').waitFor();
  assert.match(await text('.entry'), /ml/);
});
await test('too many new codes in a minute: busy is a sentence, the row stays', async () => {
  let hit = false;
  for (const code of [
    '8590000000022',
    '8590000000046',
    '8590000000053',
    '8590000000077',
    '8590000000084',
    '8590000000060',
    '8590000000121',
    '8590000000145',
  ]) {
    const s = (await api('GET', '/barcodes/' + code)).state;
    if (s === 'busy') {
      hit = true;
      await typeCode(code);
      await button('Zkusit znovu').waitFor();
      await link('Zpět').click();
      await page.getByText('Načtené kódy').waitFor();
      break;
    }
  }
  assert.ok(hit);
});

await end();
