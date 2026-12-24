// "Tuk navíc": fat that the person adds to a meal.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addPhotoEntry, analysed, settled, go, fresh, button, dialogButton, text, reads, online } = await start();

const entry = (id) => api('GET', `/entries/${id}`);
const fatOf = async (id) => (await entry(id)).added_fat?.grams ?? null;
const becomes = (id, grams, ms) => until(async () => assert.equal(await fatOf(id), grams), ms);
const row = () => button(/^Tuk navíc/).first();
const back = () => button('Odebrat: Tuk navíc');
const contents = () => page.getByRole('heading', { name: 'Z čeho se to skládá' }).locator('xpath=ancestor::section[1]');
const open = async ({ id }) => {
  await go(`/zaznam/${day()}/${id}`);
  await row().waitFor();
};
/** What the server says about the meal, not a state on the way there. */
const verdict = () => page.locator('.verdict:is(.ok, .careful, .avoid)');
const left = () => text('.left-amount');

const salad = await addEntry(0, '00:01', 'lunch', 'Salát s kuřetem', [item('kuře', 150, 200, 40, 0, 3, 4), item('zelenina', 200, 50, 2, 8, 0, 0)]);

await test('closed until a tap, one more tap adds a spoon, one takes it back', async () => {
  await fresh();
  const before = await left();
  await open(salad);
  assert.equal(await row().getAttribute('aria-expanded'), 'false');
  assert.equal(await text('.added-fat-open'), 'Tuk navíc olej, máslo, zálivka');
  assert.equal(await button('Tuk navíc olej, máslo, zálivka', { exact: true }).count(), 1);
  assert.equal(await button('Lžička 5 g').count(), 0);
  assert.equal(await back().count(), 0);
  await row().click();
  await button('Lžička 5 g').click();
  await becomes(salad.id, 5);
  await settled();
  assert.equal(await row().getAttribute('aria-expanded'), 'false');
  assert.match(await text('.added-fat-open'), /^Tuk navíc \| 5 g/);
  assert.match(await contents().innerText(), /tuk\s+navíc/);
  await reads(/Tímhle až 9 g tuku/, '.impact');
  await go('/');
  assert.notEqual(await left(), before);
  await open(salad);
  await back().click();
  await becomes(salad.id, null);
  await settled();
  assert.doesNotMatch(await contents().innerText(), /tuk\s+navíc/);
  await go('/');
  assert.equal(await left(), before);
});

await test('another amount, and nothing that is no amount', async () => {
  await open(salad);
  await row().click();
  await button('Jiné množství').click();
  await page.getByLabel('Kolik gramů').fill('0');
  await dialogButton('Přidat').click();
  await page.getByText('Napiš 1 až 100 g.').waitFor();
  await page.getByLabel('Kolik gramů').fill('7,5');
  await dialogButton('Přidat').click();
  await becomes(salad.id, 7.5);
  await settled();
  await row().click();
  assert.equal(await button('Jiné množství').getAttribute('aria-pressed'), 'true');
  await button('Lžíce 10 g').click();
  await becomes(salad.id, 10);
  await settled();
  await back().click();
  await becomes(salad.id, null);
});

await test('without a signal it counts at once and gets there later, also after a reload', async () => {
  await fresh();
  const before = await left();
  await open(salad);
  network.down = true;
  await row().click();
  await button('Lžíce 10 g').click();
  await reads(/Tímhle až 14 g tuku/, '.impact');
  assert.match(await contents().innerText(), /tuk\s+navíc/);
  // The verdict was about the meal without it.
  assert.equal(await verdict().count(), 0);
  await go('/');
  const offline = await left();
  assert.notEqual(offline, before);
  await page.reload();
  await page.locator('.left').waitFor();
  await settled();
  assert.equal(await left(), offline);
  network.down = false;
  await online();
  await becomes(salad.id, 10, 40_000);
  await settled();
  assert.equal(await left(), offline);
  await open(salad);
  await verdict().waitFor();
});

await test('a half for tomorrow is a half of what is on the screen, also while the fat waits', async () => {
  const forTomorrow = async () => {
    await button('Zbylo na zítra').click();
    await dialogButton('půlka porce').click();
    await page.locator('.copied').waitFor();
  };
  const copied = async (offset) => (await api('GET', `/days/${day(offset)}`)).entries;
  const pie = await addEntry(0, '00:03', 'lunch', 'Slaný koláč', [item('koláč', 200, 500, 10, 60, 8, 8)]);
  await fresh();
  await open(pie);
  network.down = true;
  await row().click();
  await button('Lžíce 10 g').click();
  await forTomorrow();
  network.down = false;
  await online();
  await until(async () => assert.equal((await copied(1)).length, 1), 40_000);
  const [half] = await copied(1);
  assert.equal(half.totals.fat, 9, 'a half of 8 and 10 g');
  await becomes(pie.id, 10, 40_000);
  await api('DELETE', `/entries/${half.id}`);

  // The other way round: taken back here, the server still has it.
  await fresh();
  await open(pie);
  network.down = true;
  await back().click();
  await forTomorrow();
  network.down = false;
  await online();
  await until(async () => assert.equal((await copied(1)).length, 1), 40_000);
  const [without] = await copied(1);
  assert.equal(without.totals.fat, 4);
  await becomes(pie.id, null, 40_000);
  for (const id of [without.id, pie.id]) await api('DELETE', `/entries/${id}`);
  await fresh();
  await open(salad);
});

await test('taken back before it could leave, nothing is sent', async () => {
  await back().click();
  await becomes(salad.id, null);
  await settled();
  network.down = true;
  await row().click();
  await button('Lžička 5 g').click();
  await back().click();
  await settled();
  network.down = false;
  network.seen.length = 0;
  await online();
  await sleep(2500);
  assert.equal(await fatOf(salad.id), null);
  assert(!network.seen.some((one) => /added-fat/.test(one)));
});

await test('a lost answer does not add it twice, quick taps end as the last one', async () => {
  await open(salad);
  const lost = network.rule('POST', /\/added-fat$/, 'lose', 1);
  await row().click();
  await button('Lžička 5 g').click();
  await until(async () => assert.equal(lost.hits, 1));
  await row().click();
  await button('Lžíce 10 g').click();
  await becomes(salad.id, 10, 40_000);
  await sleep(2500);
  const now = await entry(salad.id);
  assert.equal(now.added_fat.grams, 10);
  assert.equal(now.items.filter(({ added }) => added).length, 1);
  assert.equal(now.totals.fat_high, 14);
});

await test('a part of the portion takes a part of it, and the whole brings it back', async () => {
  await open(salad);
  await button('půlka porce').click();
  await until(async () => assert.equal((await entry(salad.id)).portion, 0.5));
  await settled();
  assert.equal((await entry(salad.id)).totals.fat_high, 7);
  assert.match(await text('.added-fat-open'), /10 g v celé porci/);
  await row().click();
  await button('Lžička 5 g').click();
  await becomes(salad.id, 5);
  await settled();
  assert.equal((await entry(salad.id)).totals.fat_high, 4.5);
  await button('celá porce').click();
  await until(async () => assert.equal((await entry(salad.id)).portion, 1));
  await settled();
  const whole = await entry(salad.id);
  assert.equal(whole.totals.fat_high, 9);
  assert.equal(whole.added_fat.grams, 5);
});

await test('in the editor it stays what it is until it is changed itself', async () => {
  const save = async (position, grams) => {
    await go(`/zaznam/${day()}/${salad.id}/upravit`);
    await page.getByLabel('Gramy', { exact: true }).nth(position).fill(String(grams));
    await button('Uložit').click();
    await page.waitForURL(new RegExp(`/${salad.id}$`));
    await settled();
  };
  await save(0, 75);
  assert.equal(await fatOf(salad.id), 5);
  await save(2, 8);
  const changed = await entry(salad.id);
  assert.equal(changed.added_fat, null);
  assert.equal(changed.items.length, 3);
});

await test('the editor opened right after the tap knows about it', async () => {
  const toast = await addEntry(0, '00:02', 'breakfast', 'Topinka', [item('chléb', 60, 150, 5, 30, 1)]);
  await open(toast);
  network.rule('POST', /\/added-fat$/, 'slow', 1, 1500);
  await row().click();
  await button('Lžička 5 g').click();
  await page.getByRole('link', { name: /Upravit/ }).click();
  await page.getByLabel('Gramy', { exact: true }).nth(1).waitFor();
  await page.getByLabel('Název jídla').fill('Topinka s máslem');
  await button('Uložit').click();
  await page.waitForURL(new RegExp(`/${toast.id}$`));
  const now = await entry(toast.id);
  assert.deepEqual([now.title, now.added_fat.grams], ['Topinka s máslem', 5]);
});

await test('a meal deleted meanwhile takes it along', async () => {
  const gone = await addEntry(0, '00:02', 'lunch', 'Polévka', [item('polévka', 300, 120, 5, 15, 2)]);
  await open(gone);
  await api('DELETE', `/entries/${gone.id}`);
  await row().click();
  await button('Lžička 5 g').click();
  await sleep(2500);
  await fresh();
  assert.equal(await page.getByText('Tuk navíc').count(), 0);
});

await test('deleted while the answer about the fat is lost, the meal stays deleted', async () => {
  const soup = await addEntry(0, '00:03', 'lunch', 'Polévka', [item('polévka', 300, 120, 5, 15, 2)]);
  await open(soup);
  const lost = network.rule('POST', /\/added-fat$/, 'lose', 1);
  await row().click();
  await button('Lžička 5 g').click();
  await until(async () => assert.equal(lost.hits, 1));
  await button('Smazat záznam').click();
  await until(async () => assert.equal((await api('GET', `/days/${day()}`)).entries.some(({ id }) => id === soup.id), false), 40_000);
  await sleep(1500);
  assert.equal(await page.getByText(/nesmazalo|Tuk navíc/).count(), 0);
});

await test('a correction that brings fat asks about the added one, and one tap removes it', async () => {
  const { id } = await addPhotoEntry({ note: 'rizoto', date: day(), time: '00:02', meal: 'lunch' });
  await analysed(id);
  const correct = async () => {
    const { revision } = await entry(id);
    await api('POST', `/entries/${id}/analyse`, { revision, correction: 'bylo to na másle' });
    await analysed(id);
    await open({ id });
  };
  const question = page.locator('.fat-twice', { hasText: /Tuk navíc 10\sg zůstal\.\s*Odebrat\?/ });
  // Without added fat there is nothing twice.
  await correct();
  await page.getByText('Opraveno: bylo to na másle').waitFor();
  assert.equal(await question.count(), 0);
  await row().click();
  await button('Lžíce 10 g').click();
  await becomes(id, 10);
  await settled();
  assert.equal(await question.count(), 0, 'it was added after the correction');
  await correct();
  await question.waitFor();
  if (process.env.FOOD_SHOTS) await page.screenshot({ path: `${process.env.FOOD_SHOTS}/tuk-dvakrat.png` });
  assert.equal(await fatOf(id), 10, 'nothing happens by itself');
  await button('Odebrat tuk navíc').click();
  await becomes(id, null);
  await until(async () => assert.equal(await question.count(), 0));
});

await end();
