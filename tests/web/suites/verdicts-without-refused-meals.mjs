// A meal that the server refused is only in the phone, so no verdict knows
// about it: every one says so, shows the way to it and does not calm.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addMeal, fresh, go, button, reads, text, typeCode, ask, settled,
} = await start({ beforeEach: 'startOver', analysisDelay: 0.2 });

const LIGHT = '8590000000015';
const UNCOUNTED = /Nepočítá se jídlo, které server odmítl\. Vyřeš ho v deníku\./;

/** A meal that the server refuses, on the day `date`. */
const refuse = async (date = day()) => {
  const rule = network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  await page.evaluate(async (moment) => {
    const { send } = await import('/js/queue.js');
    await send({ kind: 'meal', note: 'smažený sýr', moment });
  }, { date, time: '08:00', meal: 'breakfast' });
  await until(() => assert.equal(rule.hits, 1));
};
/** The word of the verdict in large and its colour. */
const word = async () => [await text('.advice-word'), await page.locator('.advice').first().getAttribute('class')];
const isCareful = () => until(async () => assert.deepEqual(await word(), ['Opatrně', 'advice careful']));
const isCalm = () => until(async () => assert.ok(['advice ok', 'advice asking'].includes((await word())[1])));
/** What an answer says before and after a meal is refused; it goes away with the meal. */
const losesItsCalm = async () => {
  await refuse(day(-2));
  await isCalm();
  assert.doesNotMatch(await text(), /Nepočítá se/);
  await refuse();
  await isCareful();
  await reads(UNCOUNTED);
};

await test('a product: no calm word, and the way to the refused meal', async () => {
  await typeCode(LIGHT);
  await page.locator('.advice-word').waitFor();
  await losesItsCalm();
  await page.getByRole('link', { name: 'Vyřeš ho v deníku.' }).click();
  await reads(/smažený sýr.*Tohle server nevezme/, '.day');
  await page.locator('.meal.queued').first().getByRole('button', { name: 'Smazat' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Smazat', exact: true }).click();
  await until(async () => assert.doesNotMatch(await text('.day'), /Tohle server nevezme.*Tohle server nevezme/));
});

await test('Můžu tohle?: the answer, and the line of it on the day', async () => {
  // The fake takes the dish by the length of the note: this is the fruit salad.
  await ask('misa ovoce na svaci');
  await page.locator('.advice-word').waitFor();
  await losesItsCalm();
  // One that nobody has read yet stands on the day with its verdict.
  await go('/');
  await ask('misa ovoce na svaci', { isAwaited: false });
  await go('/');
  await settled();
  await until(async () => assert.match(await text('a[href^="#/dotaz/"] .verdict'), /^Opatrně/));
});

await test('a pot: how much of it', async () => {
  const { id } = await api('POST', '/meals', { key: newKey(), title: 'Polévka', portions: 4, flags: [], cooked_grams: null, unknown: [], items: [item('zelenina', 400, 200, 8, 40, 4)] });
  await fresh();
  await go(`/moje/${id}/kolik`);
  await page.locator('.advice-word').waitFor();
  await losesItsCalm();
});

await test('what still fits: not promised for a day that is not whole', async () => {
  for (const back of [-1, -2, -3]) await addMeal('Rýže', 1, 'lunch', { date: day(back), time: '12:00' });
  await fresh();
  await go('/co-si-dat');
  await reads(/vejde celé/);
  await refuse();
  await reads(UNCOUNTED);
  assert.doesNotMatch(await text(), /vejde/i);
});

await test('more of them, and a refused change of a meal, have their own words', async () => {
  const { id } = await addMeal('Kuře', 2, 'breakfast', { time: '08:00' });
  await fresh();
  await typeCode(LIGHT);
  await isCalm();
  network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'correct', entry: { id: entry }, sentence: 'bylo to smažené' }); }, id);
  await reads(/Nepočítá se změna jídla, kterou server odmítl\. Vyřeš ji v deníku\./);
  await isCareful();
  await refuse();
  await refuse();
  await reads(/Nepočítají se jídla, která server odmítl\. Vyřeš je v deníku\./);
});

await end();
