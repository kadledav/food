// A meal is deleted at once, with a way back for a few seconds.

import assert from 'node:assert/strict';
import { day, sleep, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 0 });
const { page, network, test, end, api, entries, addEntry, go, fresh, button, reads, text } = w;
const three = async () => { const a = [];
  for (const [t, n, f] of [['08:05', 'Ovesná kaše', 5], ['12:05', 'Pečená treska', 11], ['12:30', 'Jablko', 0]]) a.push(await addEntry(0, t, t < '10' ? 'breakfast' : 'lunch', n, [item('x', 300, 280, 10, 40, f, f)]));
  return a; };
const open = async (e) => { await go(`/zaznam/${day()}/${e.id}`); await page.getByRole('heading', { name: 'Z čeho se to skládá' }).waitFor(); };
const del = async (e) => { await open(e); await button(/^Smazat/).click(); };
const count = () => page.evaluate(async () => (await import('/js/queue.js')).unsent('takeback', 'mark', 'correct').length);

await test('deleted at once, brought back whole', async () => {
  const [, fish] = await three();
  await api('POST', `/entries/${fish.id}/trouble`, { strength: 2, note: 'tlak' });
  await fresh();
  await del(fish);
  await reads(/Smazáno \| Pečená treska \| Vrátit/, '.meals');
  assert.match(await text('.left-eaten'), /Snědeno 5 z 50 g/);
  await button(/Vrátit: Pečená/).click();
  await until(async () => assert.match(await text('.left-eaten'), /Snědeno 16 z 50 g/));
  await reads(/Pečená treska \| .*Nesedlo mi to/, '.meals');
  await sleep(8000);
  const e = (await entries()).find(({ id }) => id === fish.id);
  assert.equal(e.trouble.note, 'tlak');
  assert.equal(e.revision, fish.revision);
  assert.equal(await count(), 0);
});

await test('after a few seconds it is gone', async () => {
  const [, fish] = await three();
  await fresh();
  await del(fish);
  await reads(/Smazáno/, '.meals');
  assert.equal((await entries()).length, 3);
  await until(async () => assert.equal((await entries()).length, 2), 15000);
  await until(async () => assert.doesNotMatch(await text('.meals'), /Smazáno|treska/));
});

await test('the page closed in between: still a way back, then gone', async () => {
  const [, fish, apple] = await three();
  await fresh();
  await del(fish);
  await reads(/Smazáno/, '.meals');
  await page.goto('about:blank');
  await sleep(8000);
  assert.equal((await entries()).length, 3, 'nothing is lost');
  await fresh();
  await reads(/Smazáno \| Pečená treska/, '.meals');
  await button(/Vrátit: Pečená/).click();
  await reads(/Pečená treska/, '.meals');
  await del(apple);
  await reads(/Smazáno \| Jablko/, '.meals');
  await page.reload();
  await reads(/Smazáno \| Jablko/, '.meals');
  await until(async () => assert.deepEqual((await entries()).map(({ title }) => title), ['Ovesná kaše', 'Pečená treska']), 15000);
});

await test('changed on another phone in between: it stays', async () => {
  const [, fish] = await three();
  await fresh();
  await del(fish);
  await reads(/Smazáno/, '.meals');
  const { date, time, meal, title, flags, items } = fish;
  await api('PUT', `/entries/${fish.id}`, { revision: fish.revision, date, time, meal, title: title + ' s bramborem', flags, items });
  await reads(/se mezitím změnilo, proto zůstalo/, '#notice');
  await until(async () => assert.match(await text('.meals'), /Pečená treska s bramborem/));
  assert.equal((await entries()).length, 3);
});

await test('deleted on another phone too', async () => {
  const [, fish] = await three();
  await fresh();
  await del(fish);
  await api('DELETE', `/entries/${fish.id}`);
  await until(async () => assert.equal(await count(), 0), 15000);
  assert.doesNotMatch(await text('.meals'), /treska/);
});

await test('without a signal, two at once, and a copy of it', async () => {
  const [oats, fish, apple] = await three();
  await fresh();
  network.down = true;
  await del(fish);
  await reads(/Smazáno/, '.meals');
  await go(`/zaznam/${day()}/${apple.id}`);
  await button(/^Smazat/).click();
  await reads(/Jablko/, '.meals');
  await until(async () => assert.match(await text(), /Smaže se, až bude signál/), 15000);
  await button('Vrátit').first().click().catch(() => {});
  network.down = false;
  await sleep(500);
  await until(async () => assert.ok((await entries()).length < 3), 40000);
  // The copy lives on without its origin.
  const copy = await api('POST', `/entries/${oats.id}/copy`, { key: 'copy-00001', date: day(), time: '12:25' });
  await fresh();
  await del(oats);
  await until(async () => assert.ok(!(await entries()).some(({ id }) => id === oats.id)), 15000);
  assert.ok((await entries()).some(({ id }) => id === copy.id));
});

await end();
