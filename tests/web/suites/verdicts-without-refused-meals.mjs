// A meal that the server refused is only in the phone, so no verdict knows
// about it: every one says so, shows the way to it and does not calm.

import assert from 'node:assert/strict';

import { unknownCode } from '../lib/codes.mjs';
import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addMeal, fresh, go, button, reads, text, typeCode, ask, settled, choosePhoto, photo, eat, changeProfile,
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

/** The phone judges a table by itself: 6 g of fat. */
const tableIs = async (word) => {
  network.rewrite = (path, body) => {
    if (!/^\/api\/queries\/\d+$/.test(path)) return null;
    const query = JSON.parse(body);
    if (query.analysis?.state !== 'done') return null;
    Object.assign(query.label.per_100, { kcal: 344, fat: 6, fat_high: 6, saturated_fat: 0 });
    return JSON.stringify(query);
  };
  await typeCode(unknownCode());
  await choosePhoto(await photo({ hue: 200 }), 'Vyfotit tabulku');
  await reads(word);
  network.rewrite = null;
};
const refuseProduct = async (date) => {
  const rule = network.rule('POST', /^\/api\/entries/, 'refuse', 99);
  await page.evaluate(async ({ code, moment }) => {
    const { send } = await import('/js/queue.js');
    const values = { kcal: 500, protein: 5, carbs: 50, fat: 30, fat_high: 30, fiber: 1 };
    await send({ kind: 'again', source: { item: { name: 'Bílý jogurt', grams: 100, code, source: 'open_food_facts', unit: 'g', ...values } }, title: 'Bílý jogurt', totals: values, factor: null, flags: [], barcode: code, moment });
  }, { code: LIGHT, moment: { date, time: '08:00', meal: 'breakfast' } });
  // It is tried in more than one way before it is given up.
  await until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('again')[0]?.state), 'refused'));
  rule.times = 0;
};
/** Opens the refused row to be put right and leaves it as it was. */
const lookAtTheRefused = async (screen) => {
  await go('/');
  await button('Upravit').click();
  await page.locator(screen).waitFor();
  await settled();
};

await test('a refused product that is just being put right was eaten too', async () => {
  await refuseProduct(day());
  await lookAtTheRefused('.advice-word');
  // It is not missing in what is said about itself.
  assert.doesNotMatch(await text(), /Nepočítá se/);
  await go('/');
  await reads(/Načtené kódy/);
  await tableIs(/Posoudí se, až hodnoty potvrdíš.*Nepočítá se jídlo, které server odmítl/);
  assert.doesNotMatch(await text(), /Tuk se vejde/);
  await page.reload();
  await reads(UNCOUNTED);
});

await test('the same of another day changes nothing', async () => {
  await refuseProduct(day(-2));
  await lookAtTheRefused('.advice-word');
  await go('/');
  await tableIs(/Tuk se vejde/);
  assert.doesNotMatch(await text(), /Nepočítá se/);
});

await test('a refused meal whose form is open again was eaten too', async () => {
  await refuse();
  await lookAtTheRefused('.capture');
  await page.evaluate(async () => {
    const { startScan } = await import('/js/scans.js');
    const { now } = await import('/js/format.js');
    const { key } = await startScan({ barcode: '8590000000015', moment: now() });
    location.hash = `#/kod/${key}`;
  });
  await isCareful();
  await reads(UNCOUNTED);
});

await test('a refused note can be thrown away also later, and its warning with it', async () => {
  const { id } = await addMeal('Kuře', 2, 'breakfast', { time: '08:00' });
  await fresh();
  const rule = network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'note', entry: { id: entry }, note: 'smažené' }); }, id);
  await until(() => assert.equal(rule.hits, 1));
  await page.reload();
  await reads(/Poznámka se nepřidala/);
  await button('Zahodit').click();
  await until(async () => assert.doesNotMatch(await text(), /Poznámka se nepřidala/));
  await typeCode(LIGHT);
  await isCalm();
  assert.doesNotMatch(await text(), /Nepočítá se/);
});

await test('what was eaten: neither its screen nor the answer calms', async () => {
  const { id } = await addMeal('Jablko', 1, 'lunch', { time: '12:00', flags: [] });
  await fresh();
  await go(`/zaznam/${day()}/${id}`);
  await reads(/V pohodě/);
  await refuse(day(-2));
  assert.doesNotMatch(await text(), /Nepočítá se/);
  await refuse();
  await reads(/Nejisté\. \| Nepočítá se jídlo, které server odmítl/);
  assert.doesNotMatch(await text(), /V pohodě/);
});

await test('a dish that was asked about and eaten', async () => {
  await ask('misa ovoce na svaci');
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  await until(async () => assert.match((await word())[0], /pohodě|vejde/));
  await refuse();
  await until(async () => assert.deepEqual(await word(), ['Nejisté', 'advice careful']));
  await reads(UNCOUNTED);
});

await test('eaten, and nobody said how it was made: that the fat fits is not known either', async () => {
  const { id } = await addMeal('Oběd od babičky', 1, 'lunch', { time: '12:00' });
  await fresh();
  await go(`/zaznam/${day()}/${id}`);
  await reads(/Tuk se vejde\. Zkontroluj/);
  await refuse(day(-2));
  await reads(/Tuk se vejde\. Zkontroluj/);
  await refuse();
  await reads(/Nejisté\. \| Nepočítá se jídlo, které server odmítl/);
  assert.doesNotMatch(await text(), /Tuk se vejde/);
});

await test('the same of a dish that was asked about before anybody watched the fat', async () => {
  // Without the diet the answer does not say whether it is fried and so on.
  await changeProfile({ diet: { enabled: false } });
  await fresh();
  await ask('misa ovoce na svaci');
  await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
  await page.reload();
  await page.locator('.advice-word').waitFor();
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  await until(async () => assert.deepEqual(await word(), ['Tuk se vejde', 'advice careful']));
  await refuse();
  await until(async () => assert.deepEqual(await word(), ['Nejisté', 'advice careful']));
  await reads(UNCOUNTED);
  assert.doesNotMatch(await text(), /Tuk se vejde/);
});

await end();
