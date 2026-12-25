// Troubles are written with the meal that they came after.

import assert from 'node:assert/strict';
import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 0 });
const { page, network, test, end, api, entries, addEntry, go, fresh, button, reads, text } = w;
const noDialog = () => until(async () => assert.equal(await page.locator('dialog').count(), 0));
const open = async () => { await button('Jinak').click(); await button('Potíže').click(); await reads(/Není mi po jídle dobře/, 'dialog'); };
const dayOf = (d = day()) => api('GET', `/days/${d}`);
const fill = async () => {
  await addEntry(0, '08:05', 'breakfast', 'Ovesná kaše', [item('kaše', 300, 300, 10, 40, 5, 6)]);
  await addEntry(0, '10:05', 'morning_snack', 'Jablko', [item('jablko', 150, 80, 0, 20, 0, 0)]);
  await addEntry(0, '12:00', 'lunch', 'Pečená treska s bramborem', [item('treska', 300, 400, 30, 40, 9, 11)]);
  await addEntry(0, '12:23', 'afternoon_snack', 'Skyr s malinami', [item('skyr', 300, 200, 10, 30, 3, 3)]);
};

await test('after which meal', async () => {
  await fill();
  await fresh();
  await open();
  assert.equal(await page.locator('dialog [aria-pressed="true"]').count(), 0);
  // All four meals of the day, and "I do not know".
  assert.equal(await page.locator('.from button').count(), 5);
  await page.locator('.from button', { hasText: 'Pečená treska' }).click();
  await button('dost').click();
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => { const e = (await entries()).find((x) => /treska/.test(x.title)); assert.equal(e.trouble?.strength, 2); assert.ok([0.5, 1, 1.5].includes(e.trouble.hours), String(e.trouble.hours)); });
  assert.equal((await dayOf()).troubles.length, 0);
  await reads(/Nesedlo mi to/, '.meals');
  // Again at the same meal: what was said stays.
  await open();
  await page.locator('.from button', { hasText: 'Pečená treska' }).click();
  await page.locator('#feeling-note').fill('tlak');
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => { const e = (await entries()).find((x) => /treska/.test(x.title)); assert.equal(e.trouble?.note, 'tlak'); assert.equal(e.trouble.strength, 2); });
});

await test('not known: only the time; another time changes the meals', async () => {
  await fill();
  await fresh();
  await open();
  await page.locator('.from button', { hasText: 'Skyr' }).click();
  await button('Změnit čas').click();
  await page.locator('#trouble-time').fill('09:00');
  await page.locator('#trouble-time').dispatchEvent('change');
  await until(async () => assert.deepEqual(await page.locator('.from strong').allInnerTexts(), ['Ovesná kaše', 'Nevím, nebo něco jiného']));
  // What was chosen is not left out without a word.
  await button('Zapsat', { exact: true }).click();
  await until(async () => assert.match((await text('dialog .error')), /Jídlo „Skyr s malinami“ k tomuhle času nepatří\. Oprav čas, nebo vyber něco jiného\./));
  assert.deepEqual((await dayOf()).troubles, []);
  await page.locator('.from button', { hasText: 'Nevím' }).click();
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => assert.equal((await dayOf()).troubles[0]?.time, '09:00'));
  await reads(/Potíže/, '.day');
});

await test('the chosen meal stays while the time is being changed', async () => {
  await fill();
  await fresh();
  await open();
  await page.locator('.from button', { hasText: 'Skyr' }).click();
  await button('Změnit čas').click();
  // The wheel of the hours goes before the one of the minutes.
  for (const time of ['12:05', '12:28']) {
    await page.locator('#trouble-time').fill(time);
    await page.locator('#trouble-time').dispatchEvent('change');
    assert.equal(await page.locator('.from [aria-pressed="true"]').count(), time === '12:05' ? 0 : 1);
  }
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => assert.ok((await entries()).find((x) => /Skyr/.test(x.title)).trouble));
  assert.deepEqual((await dayOf()).troubles, []);
});

await test('in pain: only how much; the meal can be added later', async () => {
  await fill();
  await fresh();
  await open();
  await button('hodně').click();
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => assert.equal((await dayOf()).troubles[0]?.strength, 3));
  const { time } = (await dayOf()).troubles[0];
  assert.ok((await entries()).every(({ trouble }) => trouble === null));
  await page.locator('.meal', { hasText: 'Potíže' }).click();
  await reads(/Upravit potíže/, 'dialog');
  await page.locator('#feeling-note').fill('tlak');
  await page.locator('.from button', { hasText: 'Pečená treska' }).click();
  await button('Uložit', { exact: true }).click();
  await noDialog();
  await until(async () => {
    const { trouble } = (await entries()).find((x) => /treska/.test(x.title));
    assert.deepEqual([trouble?.strength, trouble?.note], [3, 'tlak']);
    assert.ok(trouble.hours !== null && trouble.time <= time);
    assert.deepEqual((await dayOf()).troubles, [], 'moved, not doubled');
  });
});

const giveTo = async (title) => {
  await page.locator('.meal', { hasText: 'Potíže' }).click();
  await reads(/Upravit potíže/, 'dialog');
  await page.locator('.from button', { hasText: title }).click();
  await button('Uložit', { exact: true }).click();
  await noDialog();
};
const alone = (about) => api('POST', '/troubles', { key: newKey(), date: day(), time: '12:28', ...about });

await test('given to a meal that has a stronger one: that one stays, with both notes', async () => {
  await fill();
  const treska = (await entries()).find((x) => /treska/.test(x.title));
  await api('POST', `/entries/${treska.id}/trouble`, { key: newKey(), strength: 3, hours: 0.5, note: 'křeče' });
  await alone({ strength: 1, note: 'tlak' });
  await fresh();
  const lost = network.rule('PUT', /\/troubles\//, 'lose', 1);
  await giveTo('Pečená treska');
  await until(async () => {
    const { trouble } = (await entries()).find((x) => /treska/.test(x.title));
    assert.deepEqual([trouble.strength, trouble.hours, trouble.note], [3, 0.5, 'křeče; tlak']);
    assert.deepEqual((await dayOf()).troubles, []);
  }, 40_000);
  assert.equal(lost.hits, 1);
  await page.locator('.day .calling').waitFor();
});

await test('given to a meal that was deleted meanwhile: the trouble stays', async () => {
  await fill();
  await alone({ strength: 2, note: 'tlak' });
  await fresh();
  await reads(/Pečená treska/, '.meals');
  const treska = (await entries()).find((x) => /treska/.test(x.title));
  const asked = network.rule('POST', /\/entries\/\d+\/trouble$/, 'late', 1, 10);
  await page.locator('.meal', { hasText: 'Potíže' }).click();
  await page.locator('.from button', { hasText: 'Pečená treska' }).click();
  await api('DELETE', `/entries/${treska.id}`);
  await button('Uložit', { exact: true }).click();
  await noDialog();
  await until(async () => assert.equal(asked.hits, 1));
  // Nothing is on its way any more.
  await until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('mark', 'takeback').length), 0), 40_000);
  await page.locator('.meal', { hasText: 'Potíže' }).waitFor();
  assert.deepEqual((await dayOf()).troubles.map(({ strength, note }) => [strength, note]), [[2, 'tlak']]);
});

await test('without a signal, and on another day', async () => {
  await fill();
  await addEntry(-1, '19:05', 'dinner', 'Guláš', [item('guláš', 300, 600, 30, 40, 20, 30)]);
  await fresh();
  network.down = true;
  await open();
  await page.locator('.from button', { hasText: 'Skyr' }).click();
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await reads(/Nesedlo mi to/, '.meals');
  network.down = false;
  await until(async () => assert.ok((await entries()).find((x) => /Skyr/.test(x.title)).trouble), 40000);
  await go('/den/' + day(-1));
  await reads(/Guláš/);
  await open();
  assert.match(await text('dialog'), /Kdy/);
  await page.locator('.from button', { hasText: 'Guláš' }).click();
  await button('Zapsat', { exact: true }).click();
  await noDialog();
  await until(async () => { const t = (await dayOf(day(-1))).entries[0].trouble; assert.ok(t); assert.equal(t.hours, null); });
});

await end();
