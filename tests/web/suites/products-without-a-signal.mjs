// Barcodes without a signal and with lost answers: found later, written once.

import assert from 'node:assert/strict';

import { sleep, until } from '../lib/time.mjs';
import { start, YOGURT } from '../lib/world.mjs';

const { page, network, test, end, entries, wipe, settled, go, startOver, button, link, text, online, typeCode, openProduct } =
  await start();

const count = async () => (await entries()).length;
const signalIsBack = async () => {
  network.clear();
  await online();
};

await test('no signal: the code waits, survives a reload, is found later and written once', async () => {
  network.down = true;
  await typeCode('8590000000015');
  await page.getByText('Čeká na signál').waitFor();
  await link('Zpět').click();
  await page.getByText('Načtené kódy').waitFor();
  network.clear();
  network.rule('GET', /barcodes/, 'cut', 99);
  await page.reload();
  await page.getByText('Načtené kódy').waitFor();
  assert.match(await text('.meals'), /Kód 8 590000 000015/);
  await signalIsBack();
  await until(async () => assert.match(await text('.meals'), /Bílý jogurt/));
  const n = await count();
  await page.locator('.meals .meal').first().click();
  await page.locator('.advice').waitFor();
  await button('Zapsat').click();
  await until(async () => assert.equal(await count(), n + 1));
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('the answer of the lookup is lost: asked again, one scan', async () => {
  const r = network.rule('GET', /barcodes/, 'lose', 1);
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor({ timeout: 15000 });
  assert.equal(r.hits, 1);
});

await test('the answer of the writing is lost: written once', async () => {
  const n = await count();
  const r = network.rule('POST', /\/entries$/, 'lose', 2);
  await button('Zapsat').click();
  await until(() => assert.equal(r.hits, 2), 20000);
  await until(async () => {
    assert.equal(await count(), n + 1);
    assert.ok(!/Čeká na odeslání/.test(await text('.meals')));
  }, 20000);
  await settled();
  assert.equal(await count(), n + 1);
});

await test('written without a signal, taken back before it left', async () => {
  const n = await count();
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  network.down = true;
  await button('75 g').click();
  await page.getByText('Posouzení přijde se signálem.').waitFor();
  assert.match(await text('.impact'), /2 g tuku/);
  await button('Zapsat').click();
  await page.getByText('Zapíše se později').waitFor();
  await button('Vrátit').click();
  await signalIsBack();
  await sleep(2500);
  assert.equal(await count(), n);
});

await test('written without a signal, arrives with the amount and the flags', async () => {
  const n = await count();
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  network.down = true;
  await button('75 g').click();
  await button('nic z toho').click();
  await button('Zapsat').click();
  await page.getByText('Zapíše se později').waitFor();
  await signalIsBack();
  await until(async () => assert.equal(await count(), n + 1), 20000);
  const e = (await entries()).at(-1);
  assert.equal(e.items[0].grams, 75);
  assert.deepEqual(e.flags, []);
});

await test('the next time the flags are as the last time', async () => {
  await typeCode('8590000000015');
  await page.locator('.advice').waitFor();
  const x = await text('.product');
  assert.match(x, /75 g \| jako minule/);
  assert.match(x, /Nic smaženého, tučného ani ostrého, jako minule/);
  assert.ok(!/Neví se/.test(x));
  // Said once, so it is not asked again, only offered to be changed.
  await button('Změnit', { exact: true }).click();
  assert.equal(await button('nic z toho').getAttribute('aria-pressed'), 'true');
});

await startOver();

await test('the same product twice in a minute offline: both wait and both count', async () => {
  await wipe();
  network.rule('POST', /entries$/, 'cut', 99);
  for (let n = 0; n < 2; n++) {
    await openProduct(YOGURT);
    await button('Zapsat').click();
    await settled();
  }
  const rows = await page
    .locator('section')
    .filter({ has: page.getByRole('heading', { name: 'Čeká na odeslání' }) })
    .locator('li')
    .count();
  assert.equal(rows, 2);
  assert.match(await text('.left'), /41/);
  network.rules = [];
  await online();
  await until(async () => assert.equal((await entries()).length, 2), 40000);
  await wipe();
});

await startOver();

await test('the first one arrived with its answer lost, the second waits: still two', async () => {
  await go('/');
  await openProduct(YOGURT);
  network.rule('POST', /entries$/, 'lose', 1);
  network.rule('POST', /entries$/, 'cut', 99);
  await button('Zapsat').click();
  await settled();
  await openProduct(YOGURT);
  await button('Zapsat').click();
  await sleep(1200);
  const left = await text('.left');
  assert.match(left, /41/);
  network.rules = [];
  await online();
  await until(async () => assert.equal((await entries()).length, 2), 40000);
  await sleep(3000);
  assert.equal((await entries()).length, 2);
  assert.match(await text('.left'), /41/);
  await wipe();
});

await startOver();

await test('a logout says what waits', async () => {
  network.down = true;
  await typeCode('20000011');
  await page.getByText('Čeká na signál').waitFor();
  network.clear();
  network.rule('GET', /barcodes/, 'cut', 99);
  await go('/nastaveni');
  await button('Odhlásit', { exact: true }).first().click();
  const x = await text('dialog');
  assert.match(x, /1 načtený kód/);
});

await end();
