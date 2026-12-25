// A meal that the server refused is only in the phone, so no verdict knows
// about it: every one says so, shows the way to it and does not calm.

import assert from 'node:assert/strict';

import { unknownCode } from '../lib/codes.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { BISCUITS, item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addMeal, fresh, go, button, reads, text, typeCode, ask, settled, choosePhoto, photo, eat, changeProfile, entries, throwAway,
  addQuestion, answered, dialogButton, formButton, startOver, addPhotoEntry, analysed, openEntry,
} = await start({ beforeEach: 'startOver', analysisDelay: 0.2 });

const LIGHT = '8590000000015';
const UNCOUNTED = /Nepočítá se jídlo, které server odmítl\. Vyřeš ho v deníku\./;

/** A meal that the server refuses, on the day `date`. */
const refuse = async (date = day(), { time, meal } = { time: '08:00', meal: 'breakfast' }) => {
  const rule = network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  await page.evaluate(async (moment) => {
    const { send } = await import('/js/queue.js');
    await send({ kind: 'meal', note: 'smažený sýr', moment });
  }, { date, time, meal });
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

await test('the table of the day: at least so much, and what is not in it', async () => {
  await addMeal('Kuře', 2, 'breakfast', { time: '08:00' });
  await fresh();
  await page.getByText('Výživové hodnoty dne').click();
  const table = page.locator('.day-nutrition');
  const energy = async () => (await table.locator('tbody td').first().innerText()).replace(/\u00a0/g, ' ');
  await until(async () => assert.match(await energy(), /^\d/));
  await refuse();
  await until(async () => assert.match(await energy(), /^aspoň \d/));
  assert.match(await text('.day-nutrition'), /Nepočítá se jídlo, které server odmítl\./);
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

const HERE = /Nepočítá se jídlo, které server odmítl\./;
const CALM = /V pohodě|Tuk se vejde|teď nejvýš/;
/** The list of the day: it says once that something is missing, and no row of it calms. */
const dayIsCareful = async (why = HERE) => {
  await reads(why, '.day');
  await until(async () => {
    const shown = await text('.day');
    assert.doesNotMatch(shown, CALM);
    assert.equal(shown.match(/Nepočítá se/g).length, 1);
  });
};
const dayIsCalm = () => until(async () => {
  const shown = await text('.day');
  assert.match(shown, /V pohodě/);
  assert.match(shown, /Tuk se vejde, zkontroluj/);
  assert.doesNotMatch(shown, /něco se nepočítá|Nepočítá se/);
});
/** One that is all right and one that nobody knows the flags of. */
const eatTwo = async (date = day()) => {
  await addMeal('Jablko', 1, 'lunch', { date, time: '12:00', flags: [] });
  await addMeal('Oběd od babičky', 1, 'lunch', { date, time: '12:05' });
  await fresh();
};

/** Those of other days say their day. */
const queuedToday = () => page.locator('.meal.queued').filter({ hasNot: page.locator('.meal-side > span') });

await test('the list of the day: also while the refused meal is put right, and after a restart', async () => {
  await eatTwo();
  await dayIsCalm();
  await reads(/teď nejvýš/, '.day-top');
  await refuse(day(-2));
  await dayIsCalm();
  await refuse();
  await dayIsCareful();
  await reads(/Jablko \| Nejisté, něco se nepočítá/, '.meals');
  await reads(/Oběd od babičky \| Nejisté, něco se nepočítá/, '.meals');
  // Of the two that were refused the one of today: now it is only a draft in the form.
  await queuedToday().getByRole('button', { name: 'Upravit' }).click();
  await page.locator('.capture').waitFor();
  await settled();
  await dayIsCareful();
  await page.reload();
  await page.locator('.capture').waitFor();
  await dayIsCareful();
  await throwAway();
  await dayIsCalm();
});

await test('the list of another day', async () => {
  await eatTwo(day(-1));
  await refuse(day(-1));
  await go(`/den/${day(-1)}`);
  await dayIsCareful();
  await go('/');
  await settled();
  assert.doesNotMatch(await text('.day-top'), /Nepočítá se/);
});

await test('the list of the day with a refused product among the scanned codes', async () => {
  await eatTwo();
  await refuseProduct(day());
  await lookAtTheRefused('.advice-word');
  await go('/');
  await reads(/Načtené kódy/, '.meals');
  await dayIsCareful();
  await page.reload();
  await reads(/Načtené kódy/, '.meals');
  await dayIsCareful();
});

await test('the list of the day with a refused correction', async () => {
  await eatTwo();
  const [{ id }] = await entries();
  network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'correct', entry: { id: entry }, sentence: 'bylo to smažené' }); }, id);
  await dayIsCareful(/Nepočítá se změna jídla, kterou server odmítl\./);
  await page.reload();
  await dayIsCareful(/Nepočítá se změna jídla, kterou server odmítl\./);
});

const NO_ROOM = /[Vv]ejde|Vzít tolik/;
/** Says how much of it fits until a meal of that day is refused. */
const losesItsRoom = async (selector, said) => {
  await reads(said, selector);
  await refuse(day(-2));
  await reads(said, selector);
  await refuse();
  await reads(UNCOUNTED);
  await until(async () => assert.doesNotMatch(await text(selector), NO_ROOM));
};

await test('how much of a product fits: nobody knows', async () => {
  await typeCode(BISCUITS);
  await page.locator('.advice-word').waitFor();
  await page.locator('#product-amount').fill('100');
  await losesItsRoom('#product-most', /Vejde se nejvýš asi .*Vzít tolik/);
});

await test('how much of a pot fits: by weight and by portions', async () => {
  for (const grams of [1600, null]) {
    const { id } = await api('POST', '/meals', { key: newKey(), title: `Guláš ${grams}`, portions: 4, flags: [], cooked_grams: grams, unknown: [], items: [item('maso', 1000, 2000, 100, 40, 80)] });
    await fresh();
    await go(`/moje/${id}/kolik`);
    await reads(grams ? /Vejde se nejvýš asi .*Vzít tolik/ : /Do limitu se vejd/, '#helping-room');
    // The part that fits is not offered as a choice either.
    const parts = () => page.getByRole('group', { name: 'Porce' }).getByRole('button').count();
    assert.equal(await parts(), 5);
    await refuse();
    await reads(UNCOUNTED);
    await until(async () => assert.doesNotMatch(await text('#helping-room'), NO_ROOM));
    assert.equal(await parts(), 4);
    await page.evaluate(async () => { const { discard, unsent } = await import('/js/queue.js'); for (const { key } of unsent('meal')) await discard(key); });
  }
});

/** Words whose answer is one dish of which only a part fits: which dish it is depends on their length. */
const wordsOfHalf = async () => {
  for (let length = 1; length <= 30; length++) {
    const { dishes } = await answered((await addQuestion('x'.repeat(length))).id);
    if (dishes.length === 1 && dishes[0].verdict.portion > 0.2 && dishes[0].verdict.portion < 0.9) return 'x'.repeat(length);
  }
  throw new Error('no such dish');
};

await test('how much of a dish fits: neither at the answer, nor at the choice', async () => {
  const note = await wordsOfHalf();
  await fresh();
  await ask(note);
  await reads(/Do limitu se vejd/, '.impact ~ .fitting');
  await button('Dám si tohle').click();
  await reads(/Do limitu se vejd/, 'dialog:last-of-type');
  await dialogButton('Zrušit').click();
  await refuse();
  await reads(UNCOUNTED);
  await until(async () => assert.doesNotMatch(await text(), /Do limitu se (ne)?vejd/));
  await button('Dám si tohle').click();
  await reads(/Kolik si dáš/, 'dialog:last-of-type');
  assert.doesNotMatch(await text('dialog:last-of-type'), NO_ROOM);
  await dialogButton('Zrušit').click();
});

await test('how much of a dish fits: nor in the row of the question on the day', async () => {
  const note = await wordsOfHalf();
  await fresh();
  // Who does not wait for the answer finds it on the day.
  await ask(note, { isAwaited: false });
  await go('/');
  await reads(/vejd(e|ou)\sse /, 'a[href^="#/dotaz/"] .verdict');
  await refuse();
  await reads(HERE, '.day');
  await until(async () => assert.doesNotMatch(await text('a[href^="#/dotaz/"]'), NO_ROOM));
});

await test('how much of a meal would have fitted: not at what was eaten', async () => {
  const { id } = await addMeal('Řízek', 30, 'lunch', { time: '12:00', flags: [] });
  await fresh();
  await go(`/zaznam/${day()}/${id}`);
  await reads(/Do limitu se vejd/);
  await refuse();
  await reads(UNCOUNTED);
  assert.doesNotMatch(await text(), /Do limitu se (ne)?vejd/);
});

await test('a refused meal whose words are rubbed out is still not counted, also when they are written anew', async () => {
  await eatTwo();
  await refuse();
  await queuedToday().getByRole('button', { name: 'Upravit' }).click();
  const note = page.locator('.capture #note');
  await note.fill('');
  await settled();
  // Longer than it takes to keep what is written.
  await sleep(700);
  await dayIsCareful();
  await note.fill('tvarohový koláč');
  await sleep(700);
  await dayIsCareful();
  await page.reload();
  await note.waitFor();
  assert.equal(await note.inputValue(), 'tvarohový koláč');
  await dayIsCareful();
  await note.fill('');
  await sleep(700);
  await page.reload();
  await note.waitFor();
  await dayIsCareful();
  // With nothing written there is nothing to ask about.
  await formButton('Zrušit').click();
  await dayIsCalm();
});

await test('a refused meal moved to today by its form: today is not whole at once', async () => {
  await eatTwo();
  await refuse(day(-1));
  await dayIsCalm();
  await page.locator('.meal.queued').first().getByRole('button', { name: 'Upravit' }).click();
  await page.locator('.capture').waitFor();
  await dayIsCalm();
  await page.locator('#when-date').fill(day());
  await dayIsCareful();
  await page.locator('#when-date').fill(day(-1));
  await dayIsCalm();
});

/** Whether it says that this much is left, or that it is the most: only a meal of that day which was refused changes that. */
const becomesTheMost = async (selector, ...said) => {
  const says = (word) => until(async () => {
    const shown = await text(selector);
    for (const [before, after] of said) assert.ok(shown.includes(`${before} ${word}${after}`), `no "${before} ${word}${after}" in: ${shown}`);
  });
  await refuse(day(-2));
  await says('');
  await refuse();
  await says('nejvýš ');
};
/** So much that less is left of the day than what a meal may have. */
const eatMost = () => addMeal('Řízek', 40, 'breakfast', { time: '08:00', flags: [] });

await test('what is left of the day is the most, with a refused meal', async () => {
  const { profile } = await api('GET', '/profile');
  await changeProfile({ goal: 'lose', manual: { kcal: 1800 } });
  await eatMost();
  await fresh();
  await becomesTheMost('.left', ['Zbývá', '| 10']);
  assert.match(await text('.left-energy'), /^Zbývá nejvýš \| 1 400|^Zbývá nejvýš 1 400/);
  await changeProfile({ diet: { enabled: false } });
  await page.reload();
  await reads(/Zbývá nejvýš/, '.left');
  await changeProfile(profile);
});

await test('what is left after a product and at the meal', async () => {
  await eatMost();
  await fresh();
  await typeCode(LIGHT);
  await page.locator('.advice-word').waitFor();
  await becomesTheMost('.product', ['Na oběd zbývá', '10 g'], ['pak dnes zbude', '']);
});

await test('what is left after a helping from a pot', async () => {
  const { id } = await api('POST', '/meals', { key: newKey(), title: 'Polévka', portions: 4, flags: [], cooked_grams: null, unknown: [], items: [item('zelenina', 400, 200, 8, 40, 16)] });
  await eatMost();
  await fresh();
  await go(`/moje/${id}/kolik`);
  await page.locator('.advice-word').waitFor();
  await becomesTheMost('#screen', ['Na oběd zbývá', '10 g'], ['pak dnes zbude', '6 g']);
});

await test('what is left after a dish, before and after it is eaten, and over a menu', async () => {
  await eatMost();
  await fresh();
  await ask('misa ovoce na svaci');
  await becomesTheMost('#screen', ['Na oběd zbývá', '10 g'], ['pak dnes zbude', '9 g']);
  await eat('celá porce');
  await reads(/dnes zbývá nejvýš 9 g/);
  await startOver();
  await ask('listek');
  await becomesTheMost('.answer-top', ['Dnes zbývá', '50 g']);
});

await test('what is left after what was eaten', async () => {
  const { id } = await eatMost();
  await fresh();
  await go(`/zaznam/${day()}/${id}`);
  await becomesTheMost('.impact', ['pak dnes zbývá', '10 g']);
});

await test('what is left for the next meal', async () => {
  for (const back of [-1, -2, -3]) {
    await addMeal('Rýže', 1, 'lunch', { date: day(back), time: '12:00', flags: [] });
    await addMeal('Smažený sýr', 30, 'lunch', { date: day(back), time: '12:10' });
  }
  await eatMost();
  await fresh();
  await go('/co-si-dat');
  await reads(/zbývá jen 10 g/);
  await reads(/Dnes zbývá 10 g/);
  await refuse(day(-2));
  await reads(/zbývá jen 10 g/);
  await refuse();
  await reads(/Dnes zbývá nejvýš 10 g/);
  assert.match(await text(), /na dnešek zbývá nejvýš 10 g/);
});

await test('what is left after the usual meal, and before it', async () => {
  // It is shown before it is written when it is too fat for a meal, or for what is left of the day.
  for (const [fat, eaten, said] of [[20, false, ['Pak dnes zbude', '30 g']], [12, true, ['Na oběd zbývá', '10 g']]]) {
    await startOver();
    for (const back of [-1, -2, -3, -4]) await addMeal('Těstoviny', fat, 'lunch', { date: day(back), time: '12:10', flags: [] });
    if (eaten) await eatMost();
    await fresh();
    for (const [date, word] of [[day(-2), ''], [day(), 'nejvýš ']]) {
      await refuse(date);
      await button('Ukázat Těstoviny').click();
      await reads(new RegExp(`${said[0]} ${word}${said[1]}`), 'dialog:last-of-type');
      await dialogButton('Zrušit').click();
    }
    await page.evaluate(async () => { const { discard, unsent } = await import('/js/queue.js'); for (const { key } of unsent('meal')) await discard(key); });
  }
});

await test('what was eaten before at the same meal is not the most when something of it is not counted', async () => {
  const lunch = { time: '12:05', meal: 'lunch' };
  await addMeal('Rýže', 5, 'lunch', { time: '12:00', flags: [] });
  const apple = await addMeal('Jablko', 2, 'lunch', { time: '12:10', flags: [] });
  await fresh();
  await openEntry(apple.id);
  await reads(/K obědu už bylo nejvýš 5 g tuku\./);
  // Another meal of the day says nothing about the lunch.
  await refuse();
  await reads(UNCOUNTED);
  await reads(/K obědu už bylo nejvýš 5 g tuku\./);
  await refuse(day(), lunch);
  await reads(/K obědu už bylo 5 g tuku a něco se nepočítá\./);

  await startOver();
  await addMeal('Rýže', 5, 'lunch', { time: '12:00', flags: [] });
  await fresh();
  await ask('misa ovoce na svaci');
  await eat('celá porce');
  await reads(/K obědu už bylo nejvýš 5 g tuku\./);
  await refuse(day(), lunch);
  await reads(/K obědu už bylo 5 g tuku a něco se nepočítá\./);
});

await test('nor when there is a meal without values', async () => {
  await addMeal('Rýže', 5, 'lunch', { time: '12:00', flags: [] });
  await analysed((await addPhotoEntry({ note: 'nesmysl', date: day(), time: '12:05' })).id);
  const { id } = await addMeal('Jablko', 2, 'lunch', { time: '12:10', flags: [] });
  await fresh();
  await openEntry(id);
  await reads(/K obědu už bylo 5 g tuku\. K obědu je zapsané i jídlo bez úplných hodnot, tuku může být víc\./);
});

await end();
