// A meal put right by a sentence, and what is remembered from it.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addPhotoEntry, analysed, settled, go, button, text, reads } = await start({
  analysisDelay: 0.6,
});

const entry = (id) => api('GET', `/entries/${id}`);
const analysedAll = ({ id }) => analysed(id);
const write = async (sentence) => {
  if ((await button('Opravit větou').count()) === 0) await button(/^Opravit( znovu)?$/).first().click();
  await page.getByLabel('Napiš, co je jinak').fill(sentence);
  await button('Opravit větou').click();
};
const one = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [
  item('kuře', 150, 200, 40, 0, 3, 6),
  item('rýže', 180, 235, 5, 50, 1, 2),
]);

await test('values change and one tap takes it back', async () => {
  await go(`/entries/${day()}/${one.id}`);
  await write('bylo to na másle');
  await page.getByText('Opravuje se: bylo to na másle').waitFor();
  assert.equal(await button('Opravit větou').count(), 0, 'not offered while it runs');
  await page.getByText('Opraveno: bylo to na másle').waitFor();
  await until(async () => assert.equal((await entry(one.id)).items.length, 3));
  assert.match(await text('.items'), /máslo/);
  const x = await text('.written');
  assert.match(x, /Předtím až 8 g tuku, 435 kcal/);
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal(await page.locator('.items li').count(), 2));
  assert.equal((await entry(one.id)).items.length, 2);
  assert.equal(await page.locator('.written').count(), 0);
});

await test('a failure keeps the values and offers the same sentence', async () => {
  await write('odmitni to');
  await reads(/Podle téhle věty to opravit nešlo/);
  await button('Opravit', { exact: true }).click();
  assert.equal(await page.getByLabel('Napiš, co je jinak').inputValue(), 'odmitni to');
  assert.equal((await entry(one.id)).totals.kcal, 435);
  assert.equal(await button('Zkusit přesněji').count(), 0);
  await write('jen půl');
  await until(async () => assert.equal(Math.round((await entry(one.id)).totals.kcal), 218));
  await page.getByText('Opraveno: jen půl').waitFor();
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await entry(one.id)).totals.kcal, 435));
});

await test('a lost answer, corrected once only', async () => {
  await go(`/entries/${day()}/${one.id}`);
  const r = network.rule('POST', /\/analyse$/, 'lose', 1);
  await write('bylo to na másle');
  await until(async () => assert.equal(r.hits, 1));
  await until(async () => {
    assert.equal((await entry(one.id)).items.length, 3);
    assert.equal(await page.getByText('Opraveno: bylo to na másle').count(), 1);
  }, 20000);
  await sleep(4000);
  assert.equal((await analysedAll(one)).items.length, 3);
  assert.equal(await page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).length), 0);
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => {
    assert.equal((await entry(one.id)).items.length, 2);
    assert.equal(await page.locator('.written').count(), 0);
  });
  await settled();
});

await test('without a signal it waits, survives a reload and is sent once', async () => {
  network.down = true;
  await write('bylo to na másle');
  await page.getByText('Čeká na signál').waitFor();
  await page.reload();
  await page.getByText('bylo to na másle', { exact: true }).waitFor();
  await go('/');
  await page.getByText('Oprava čeká na odeslání').waitFor();
  network.down = false;
  await until(async () => assert.equal((await analysedAll(one)).items.length, 3), 40000);
  await sleep(1500);
  assert.equal((await analysedAll(one)).items.length, 3);
  await go(`/entries/${day()}/${one.id}`);
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => {
    assert.equal((await entry(one.id)).items.length, 2);
    assert.equal(await page.locator('.written').count(), 0);
  });
  await settled();
});

await test('cancelled while it waits, nothing is sent', async () => {
  network.down = true;
  await write('bylo to na másle');
  await page.getByText('Čeká na signál').waitFor();
  await button('Zrušit opravu').click();
  await button('Opravit', { exact: true }).waitFor();
  network.down = false;
  await sleep(4500);
  assert.equal((await analysedAll(one)).items.length, 2);
});

await test('the meal changed meanwhile, so the sentence is asked again', async () => {
  network.down = true;
  await write('jen půl');
  await button('Zrušit opravu').waitFor();
  const e = await entry(one.id);
  await api('PUT', `/entries/${e.id}`, {
    revision: e.revision,
    date: e.date,
    time: e.time,
    meal: e.meal,
    title: 'Kuře s bramborem',
    flags: e.flags,
    items: e.items,
  });
  network.down = false;
  await page.getByText('Jídlo se mezitím změnilo').waitFor({ timeout: 40000 });
  await button('Opravit znovu').click();
  assert.equal(await page.getByLabel('Napiš, co je jinak').inputValue(), 'jen půl');
  assert.equal((await analysedAll(one)).totals.kcal, 435);
  await button('Opravit větou').click();
  await until(async () => assert.equal(Math.round((await analysedAll(one)).totals.kcal), 218));
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await entry(one.id)).totals.kcal, 435));
});

await test('remembered: offered at the item, used and refused, never by itself', async () => {
  let e = await analysedAll(await addPhotoEntry({ note: 'x', date: day(), time: '00:02' }));
  await api('PUT', '/entries/' + e.id, {
    revision: e.revision,
    date: e.date,
    time: e.time,
    meal: e.meal,
    title: e.title,
    flags: e.flags,
    items: e.items.map((i) => ({ ...i, fat: 0.2, fat_high: 0.2, saturated_fat: null })),
  });
  const f = await analysedAll(await addPhotoEntry({ note: 'x', date: day(), time: '00:03' }));
  const g = await analysedAll(await addPhotoEntry({ note: 'x', date: day(), time: '00:04' }));
  assert.ok(f.proposals.length > 0);
  await go(`/entries/${day()}/${f.id}`);
  await page.locator('.remembered').first().scrollIntoViewIfNeeded();
  assert.equal((await entry(f.id)).items[0].fat_high, f.items[0].fat_high);
  await page.locator('.remembered').first().getByRole('button', { name: 'Použít' }).click();
  await until(async () => assert.equal((await entry(f.id)).items[f.proposals[0].position].fat_high, 0.2));
  await go(`/entries/${day()}/${g.id}`);
  const n = await page.locator('.remembered').count();
  await page.locator('.remembered').first().getByRole('button', { name: 'Nechat' }).click();
  await until(async () => assert.equal(await page.locator('.remembered').count(), n - 1));
  assert.deepEqual((await entry(g.id)).items, g.items);
});

await end();
