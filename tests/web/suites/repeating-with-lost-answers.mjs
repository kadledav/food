// A meal written again on a bad network: once, and undone for good.

import assert from 'node:assert/strict';

import { sleep, untilTrue } from '../lib/time.mjs';
import { start, newKey } from '../lib/world.mjs';

const { page, network, test, end, api, entries, settled, fresh, button, text } = await start({ serviceWorkers: 'allow' });

const EAT = /^\/api\/meals\/\d+\/eat$/;

const ENTRY = /^\/api\/entries\/\d+/;
const COPY = /^\/api\/entries\/\d+\/copy$/;
const ENTRIES = /^\/api\/entries$/;

const jinak = async () => {
  await button('Jinak').click();
  await page.locator('dialog .again').first().waitFor();
};

const again = async () => {
  await jinak();
  await page.locator('dialog .again').first().click();
  await page.locator('.just-written .written').waitFor();
};

const half = async () => {
  await page.locator('.just-written').getByRole('button', { name: /porce/i }).click();
  await page.locator('dialog').getByRole('button', { name: 'půlka porce' }).click();
};

for (const own of [false, true]) {
  const R = own ? EAT : COPY,
    n = own ? ' (own meal)' : '';
  if (own) {
    const e = (await entries(-1))[0];
    await api('POST', '/meals', { key: newKey(), entry_id: e.id, title: 'Kuře s rýží' });
    await fresh();
    await settled();
  }
  await test('A1 lost answers: one entry' + n, async () => {
    network.rule('POST', R, 'lose', 2);
    await again();
    await untilTrue(async () => network.seen.filter((x) => /POST/.test(x) && /(copy|eat)$/.test(x)).length === 3, 20000);
    await settled();
    assert.equal((await entries()).length, 1);
    assert.equal(await page.locator('.meal').count(), 1);
  });
  await test('A2 undo after a lost answer: nothing' + n, async () => {
    network.rule('POST', R, 'lose', 1);
    network.rule('GET', /session/, 'cut', 2);
    network.rule('POST', R, 'cut', 99);
    await again();
    await untilTrue(async () => (await entries()).length === 1);
    await settled();
    await button('Vrátit').click();
    await untilTrue(async () => (await entries()).length === 0);
    await sleep(3000);
    assert.equal((await entries()).length, 0);
    assert.equal(await page.locator('.meal').count(), 0);
  });
  await test('A3 undo while it is on its way' + n, async () => {
    network.rule('POST', R, 'late', 1, 2000);
    await again();
    await button('Vrátit').click();
    await sleep(3500);
    assert.equal((await entries()).length, 0);
    assert.equal(await page.locator('.meal').count(), 0);
  });
  await test('A4 another portion after a lost answer' + n, async () => {
    network.rule('POST', R, 'lose', 1);
    network.rule('POST', R, 'cut', 2);
    network.rule('GET', /session/, 'cut', 4);
    await again();
    await untilTrue(async () => (await entries()).length === 1);
    await settled();
    await half();
    await untilTrue(async () => (await entries())[0]?.portion === 0.5, 25000);
    assert.equal((await entries()).length, 1);
    assert.equal((await entries())[0].totals.fat_high, 4);
  });
  await test('A5 undo of a confirmed one with a lost answer' + n, async () => {
    await again();
    await untilTrue(async () => (await entries()).length === 1);
    await settled();
    network.rule('DELETE', ENTRY, 'lose', 1);
    await button('Vrátit').click();
    await untilTrue(async () => (await entries()).length === 0);
    await sleep(4500);
    assert.equal((await entries()).length, 0);
    assert.equal(await page.locator('.meal').count(), 0);
  });
  await test('A6 offline: counted, and after a reload written once' + n, async () => {
    network.down = true;
    await again();
    await settled();
    const s = await text('.day-top');
    assert.match(s, own ? /Zbývá \| 42/ : /nejvýš|Zbývá \| 42/);
    await page.reload();
    await page.locator('.meal').waitFor();
    network.down = false;
    await untilTrue(async () => (await entries()).length === 1, 40000);
    await settled();
    assert.equal(await page.locator('.meal').count(), 1);
  });
}

await end();
