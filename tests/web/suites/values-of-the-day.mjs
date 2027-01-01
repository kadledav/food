// What the day says at first sight: the overview of what was eaten against the
// goal, the values of each meal and the energy of each sitting. What nobody
// knows is never a zero there.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addEntry, addPhotoEntry, changeProfile, fresh, go, startOver, settled, button, text, reads, onAnotherPhone, online,
} = await start();

const PORRIDGE = item('kaše', 300, 400, 15, 60, 6, 8, 7);
const CHICKEN = item('kuře s rýží', 400, 500, 45, 55, 7, 9, 2);
const SOUP = item('polévka', 250, 120, 5, 12, 4, 6, 2);
const row = async (name) => (await page.locator('a.meal', { hasText: name }).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const sitting = async (name) => (await page.locator('.meals h2', { hasText: name }).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
/** {name: [value, goal]} of the overview, as it is heard */
const overview = async () => Object.fromEntries(await page.locator('.eaten .values > div').evaluateAll((all) => all.map((one) => {
  const plain = (elements) => elements.map((element) => element.textContent).join(' ').replace(/\u00a0/g, ' ').replace(/ +/g, ' ').trim();
  const copy = one.cloneNode(true);
  const goal = copy.querySelector('.eaten-goal');
  goal?.remove();
  return [plain([copy.querySelector('dt')]), [plain([...copy.querySelectorAll('dd')]), goal && plain([goal.querySelector('.visually-hidden')])]];
})));
const table = async () => Object.fromEntries(await page.locator('.day-nutrition tbody tr').evaluateAll((all) => all.map((one) => [...one.children].map((cell) => cell.textContent.replace(/\u00a0/g, ' ').trim()))));
const partly = () => api('POST', '/entries', { key: newKey(), date: day(), time: '12:20', meal: 'lunch', title: 'Polévka s něčím', items: [SOUP], unknown: ['něco'], flags: [] });
const SALAD = item('salát', 150, 40, 2, 6, 0, 0, 2);
const salad = () => api('POST', '/entries', { key: newKey(), date: day(), time: '12:25', meal: 'lunch', title: 'Salát s dresinkem', items: [SALAD], unknown: ['dresink'], flags: [] });
const eat = async () => {
  await addEntry(0, '08:00', 'breakfast', 'Ovesná kaše', [PORRIDGE]);
  await addPhotoEntry({ time: '12:05', meal: 'lunch', title: 'Kuře s rýží', hue: 90, items: [CHICKEN] });
};
/** Writes a meal of which only this phone knows. */
const writeHere = () => page.evaluate(async (date) => {
  await (await import('/js/queue.js')).send({ kind: 'meal', note: 'dva rohlíky', moment: { date, time: '12:25', meal: 'lunch' } });
}, day());

const { profile: plain } = await api('GET', '/profile');

await test('without a goal: what was eaten, and only the limit of fat', async () => {
  await eat();
  await fresh();
  assert.deepEqual(await overview(), { Energie: ['900 kcal 3 766 kJ', null], Tuky: ['17', 'z 50 g'], Bílkoviny: ['60 g', null], Sacharidy: ['115 g', null], Cukry: ['neví se', null], Vláknina: ['9 g', null] });
  assert.equal(await page.locator('.eaten .eaten-bar').count(), 1);
});

await changeProfile({ height_cm: 178, birth_year: 1985, sex: 'male', activity: 'light', goal: 'keep', manual: { kcal: 2000, protein: 120, carbs: 230, fat: 50, fiber: 30 } });
await api('PUT', `/weights/${day()}`, { kg: 78, sure: true });

await test('with a goal: each value against it, energy in both units', async () => {
  await fresh();
  assert.deepEqual(await overview(), {
    Energie: ['900 3 766 kJ', 'ze 2 000 kcal'], Tuky: ['17', 'z 50 g'], Bílkoviny: ['60', 'ze 120 g'], Sacharidy: ['115', 'ze 230 g'], Cukry: ['neví se', null], Vláknina: ['9', 'ze 30 g'],
  });
  const shares = await page.locator('.eaten .eaten-bar > i').evaluateAll((all) => all.map((one) => one.style.width));
  assert.deepEqual(shares, ['45%', '50%', '50%', '34%', '30%']);
  assert.equal(await text('.left-eaten'), 'Snědeno');
});

await test('a meal and a sitting say their values, and what the large number is', async () => {
  assert.match(await row('Kuře s rýží'), /\| 9 g \| tuku \| 12:05 \| 500 kcal, bílkoviny 45 g, sacharidy 55 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | 500 kcal, 9 z 15 g tuku');
  assert.equal(await sitting('Snídaně'), 'Snídaně | 400 kcal, 8 z 15 g tuku');
});

/** iPhone 16 Pro with the app from its home screen: the clock is over the page and the line for the thumb under it. */
const onIPhone = (body) => onAnotherPhone({ viewport: { width: 402, height: 874 }, serviceWorkers: 'block' }, async (q) => {
  await settled(q);
  await body(await q.evaluate(() => {
    const at = (selector) => document.querySelector(selector).getBoundingClientRect().bottom;
    return { row: at('.meal'), photo: at('.meal .meal-photo, .meal > :first-child'), name: at('.meal strong'), number: at('.meal-side > strong'), edge: document.querySelector('.bar').getBoundingClientRect().top, top: getComputedStyle(document.querySelector('.day-top')).paddingTop };
  }));
}, (q) => q.route('**/css/app.css', async (route) => {
  const answer = await route.fetch();
  await route.fulfill({ response: answer, body: (await answer.text()).replaceAll('env(safe-area-inset-top)', '62px').replaceAll('env(safe-area-inset-bottom)', '34px') });
}));

await test('the first meal is on the first screen of the iPhone it is made for, from its home screen', async () => {
  const { profile } = await api('GET', '/profile');
  const whole = ({ row: bottom, edge, top }) => {
    assert.ok(parseFloat(top) > 62, `the insets are there: ${top}`);
    assert.ok(bottom <= edge, `${bottom} of ${edge}`);
  };
  const recognized = ({ photo, name, number, edge }) => assert.ok(Math.max(photo, name, number) <= edge, `${photo}, ${name}, ${number} of ${edge}`);
  await onIPhone(whole);
  await changeProfile({ goal: 'lose', target_weight_kg: 72, manual: plain.manual });
  await onIPhone(whole);
  const { id } = await partly();
  await onIPhone(recognized);
  await changeProfile(profile);
  await onIPhone(recognized);
  await api('DELETE', `/entries/${id}`);
});

await test('a tap anywhere on the overview shows the whole table and hides it again', async () => {
  const whole = page.getByRole('table', { name: 'Výživové hodnoty dne' });
  const more = page.locator('.eaten-more');
  assert.equal(await whole.count(), 0);
  assert.equal(await more.getAttribute('aria-expanded'), 'false');
  const { x, y, width, height } = await page.locator('.eaten dd', { hasText: '115' }).boundingBox();
  await page.touchscreen.tap(x + width / 2, y + height / 2);
  await whole.waitFor();
  assert.equal(await more.getAttribute('aria-expanded'), 'true');
  assert.match(await more.innerText(), /^Míň/);
  assert.match(await text('.day-nutrition'), /Energie\s3 766 kJ \/ 900 kcal/);
  // Not one more tap at once: the second half of a double tap does nothing in the app.
  await more.click();
  await whole.waitFor({ state: 'hidden' });
  assert.match(await more.innerText(), /^Víc/);
  // From the keyboard too, and the focus stays on it.
  await more.press('Enter');
  await whole.waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.className), 'eaten-more');
  await more.press('Enter');
});

await test('something in a meal is not known: at least so much, there and in the sums', async () => {
  const { id } = await partly();
  await fresh();
  assert.match(await row('Polévka s něčím'), /\| aspoň(?: \| )?\s?6 g \| tuku \| 12:20 \| aspoň 120 kcal, bílkoviny aspoň 5 g, sacharidy aspoň 12 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | aspoň 620 kcal, aspoň 15 z 15 g tuku');
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  // Said once for the eyes, with each value for who listens.
  assert.deepEqual((await overview()).Bílkoviny, ['aspoň 65', 'ze 120 g']);
  assert.deepEqual((await overview()).Energie, ['aspoň 1 020 4 268 kJ', 'ze 2 000 kcal']);
  await api('DELETE', `/entries/${id}`);
});

await test('fat that nobody knows is no zero, wherever it stands', async () => {
  await startOver();
  await salad();
  await fresh();
  assert.match(await row('Salát s dresinkem'), /\| neví se \| tuk \| 12:25 \| aspoň 40 kcal, bílkoviny aspoň 2 g, sacharidy aspoň 6 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | aspoň 40 kcal, tuk neví se');
  assert.deepEqual((await overview()).Tuky, ['neví se', null]);
  await button(/^Víc/).click();
  assert.equal((await table()).Tuky, 'neví se');
  await button(/^Míň/).click();
  await startOver();
  await eat();
});

await test('a fat over the limit of the day is marked, more than a goal is not', async () => {
  const { id } = await addEntry(0, '18:30', 'dinner', 'Smažený sýr', [item('smažený sýr', 200, 1500, 80, 20, 40, 45, 1)]);
  await fresh();
  assert.deepEqual((await overview()).Tuky, ['62', 'z 50 g']);
  assert.deepEqual((await overview()).Bílkoviny, ['140', 'ze 120 g']);
  const marked = await page.locator('.eaten .eaten-bar').evaluateAll((all) => all.map((one) => one.classList.contains('over')));
  assert.deepEqual(marked, [false, false, false, true, false]);
  const [over, plainBar] = await page.locator('.eaten .eaten-bar > i').evaluateAll((all) => [all[3], all[2]].map((one) => getComputedStyle(one).backgroundColor));
  assert.notEqual(over, plainBar);
  await api('DELETE', `/entries/${id}`);
});

await test('the table is hidden without a signal: the meals come back up', async () => {
  await fresh();
  const height = () => page.locator('.day-top').evaluate((one) => one.getBoundingClientRect().height);
  await button(/^Víc/).click();
  const open = await height();
  network.down = true;
  await page.evaluate(() => dispatchEvent(new Event('focus')));
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await page.getByText('Tohle je poslední známý stav.').waitFor();
  await button(/^Míň/).click();
  const folded = await height();
  assert.ok(folded < open - 200, `${folded} of ${open}`);
  network.down = false;
  await online();
  await page.getByText('Tohle je poslední známý stav.').waitFor({ state: 'hidden' });
});

await test('an added fat that the server refused was eaten too', async () => {
  const { id } = await addEntry(0, '12:30', 'lunch', 'Brambory', [item('brambory', 200, 160, 4, 34, 0.2, 0.3, 3)]);
  await fresh();
  network.rule('POST', /\/added-fat$/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'fat', entry: { id: entry }, grams: 10 }); }, id);
  await page.getByText('Tuk navíc se nepřidal, otevři jídlo').waitFor();
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  assert.match(await text('.left-label'), /nejvýš/);
  assert.match(await row('Brambory'), /aspoň 160 kcal, bílkoviny aspoň 4 g/);
  assert.match(await sitting('Oběd'), /^Oběd \| aspoň 660 kcal, /);
  await api('DELETE', `/entries/${id}`);
  await page.evaluate(async (entry) => { const queue = await import('/js/queue.js'); for (const job of queue.unsent('fat')) if (job.entry.id === entry) await queue.discard(job.key); }, id);
  await fresh();
});

/** Here `wanted` grams of the only food are said without a signal, another phone says `other` meanwhile, and then the signal is back. */
const clash = async ({ id, wanted, other, address = '/' }) => {
  await go(address);
  await page.locator('.left, .eaten').first().waitFor();
  await settled();
  network.down = true;
  await page.evaluate(async ([entry, grams]) => {
    const { knownEntry } = await import('/js/diary.js');
    await (await import('/js/weighed.js')).setGrams(knownEntry(entry), 0, grams);
  }, [id, wanted]);
  const before = await api('GET', `/entries/${id}`);
  const [{ grams, ...food }] = before.items;
  await api('PUT', `/entries/${id}`, { ...before, items: [Object.fromEntries(Object.entries({ grams, ...food }).map(([name, value]) => [name, typeof value === 'number' ? value * other / grams : value]))] });
  network.down = false;
  await online();
  await page.getByText('Množství se nezměnilo, otevři jídlo').waitFor();
  await until(async () => assert.match(await page.evaluate(async () => (await import('/js/queue.js')).unsent('amount')[0]?.problem), /^Jídlo se mezitím změnilo/));
};
const POTATOES = item('brambory s máslem', 200, 230, 4, 34, 9, 12, 3);
const forget = async (id, kind) => {
  await api('DELETE', `/entries/${id}`);
  await page.evaluate(async ([entry, kind]) => { const queue = await import('/js/queue.js'); for (const job of queue.unsent(kind)) if (job.entry.id === entry) await queue.discard(job.key); }, [id, kind]);
  await fresh();
};
const isRow = (name, pattern) => until(async () => assert.match(await row(name), pattern));

await test('a larger weight that somebody else got in the way of was eaten too', async () => {
  const { id } = await addEntry(0, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await clash({ id, wanted: 400, other: 250 });
  await isRow('Brambory', /aspoň 15 g/);
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  assert.match(await text('.left-label'), /nejvýš/);
  assert.match(await sitting('Oběd'), /aspoň [\d ]+ kcal, aspoň/);
  // The meal itself says the same.
  await page.locator('a.meal', { hasText: 'Brambory' }).click();
  await reads(/Tímhle nejméně 11 až 15 g tuku, pak dnes zbývá nejvýš/, '.impact');
  await reads(/Tuky[\s|]+aspoň 11 až 15 g/, '.nutrition');
  await reads(/brambory s máslem: 400 g/);
  assert.doesNotMatch(await text('.verdict'), /15 g/);
  await forget(id, 'amount');
});

await test('a smaller weight that somebody else got in the way of says nothing about the sum', async () => {
  const { id } = await addEntry(0, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await clash({ id, wanted: 100, other: 250 });
  await isRow('Brambory', /15 g/);
  assert.equal(await text('.left-eaten'), 'Snědeno');
  assert.doesNotMatch(await row('Brambory'), /aspoň/);
  await forget(id, 'amount');
});

await test('the same on a day in the past', async () => {
  const { id } = await addEntry(-2, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await clash({ id, wanted: 400, other: 250, address: `/day/${day(-2)}` });
  await isRow('Brambory', /aspoň 15 g/);
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  await forget(id, 'amount');
});

await test('the screen of a meal has what somebody else has made of it as soon as a weight is refused', async () => {
  const { id } = await addEntry(0, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await clash({ id, wanted: 400, other: 250 });
  await page.locator('a.meal', { hasText: 'Brambory' }).click();
  await reads(/250 g/, '.items');
  await page.evaluate(async (entry) => { const queue = await import('/js/queue.js'); for (const job of queue.unsent('amount')) if (job.entry.id === entry) await queue.discard(job.key); }, id);
  await settled();
  await page.evaluate(async (entry) => {
    const { knownEntry } = await import('/js/diary.js');
    window.known = knownEntry(entry);
  }, id);
  const before = await api('GET', `/entries/${id}`);
  await api('PUT', `/entries/${id}`, { ...before, items: [Object.fromEntries(Object.entries(before.items[0]).map(([name, value]) => [name, typeof value === 'number' ? value * 300 / 250 : value]))] });
  await page.evaluate(async () => (await import('/js/weighed.js')).setGrams(window.known, 0, 400));
  await page.getByText(/Jídlo se mezitím změnilo\. Podívej se/).waitFor();
  await until(async () => assert.match(await text('.items'), /300 g/), 5000);
  await forget(id, 'amount');
});

await test('the screen of a meal with a refused fat says at least, too', async () => {
  const { id } = await addEntry(0, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await go(`/entries/${day()}/${id}`);
  await reads(/Tímhle až 12 g tuku/, '.impact');
  network.rule('POST', /\/added-fat$/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'fat', entry: { id: entry }, grams: 10 }); }, id);
  await reads(/Tímhle nejméně 9 až 12 g tuku, pak dnes zbývá nejvýš/, '.impact');
  await reads(/Tuky[\s|]+aspoň 9 až 12 g/, '.nutrition');
  assert.doesNotMatch(await text('.verdict'), /12 g/);
  await forget(id, 'fat');
});

await test('a refused fat that was thrown away is no more at least, though another meal of the day still is', async () => {
  const other = await addEntry(0, '12:30', 'lunch', 'Brambory', [POTATOES]);
  await clash({ id: other.id, wanted: 400, other: 250 });
  const { id } = await addEntry(0, '18:30', 'dinner', 'Kaše', [PORRIDGE]);
  await go(`/entries/${day()}/${id}`);
  await reads(/Tímhle až 8 g tuku/, '.impact');
  network.rule('POST', /\/added-fat$/, 'refuse', 1);
  await page.evaluate(async (entry) => { await (await import('/js/queue.js')).send({ kind: 'fat', entry: { id: entry }, grams: 10 }); }, id);
  await reads(/Tímhle nejméně 6 až 8 g tuku/, '.impact');
  await settled();
  await button('Zahodit', { exact: true }).click();
  await until(async () => assert.match(await text('.impact'), /Tímhle až 8 g tuku/), 5000);
  await reads(/Tuky\s+6 až 8 g/, '.nutrition');
  await forget(id, 'fat');
  await forget(other.id, 'amount');
});

await test('a meal that waits in the phone and one that the server refused are in no sum, and it is said', async () => {
  await fresh();
  network.down = true;
  await writeHere();
  await until(async () => assert.equal(await text('.left-eaten'), 'Snědeno aspoň'));
  await reads(/jedno jídlo se ještě počítá/, '.left-counting');
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 500 kcal, 9 z 15 g tuku');
  network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  network.down = false;
  await online();
  await page.getByText('Nezapsalo se').waitFor();
  await until(async () => assert.equal(await text('.left-eaten'), 'Snědeno aspoň'));
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 500 kcal, 9 z 15 g tuku');
});

await test('when nothing is known yet no value is a zero, and when nothing was eaten all are', async () => {
  await startOver();
  assert.deepEqual((await overview()).Energie, ['0 0 kJ', 'ze 2 000 kcal']);
  assert.equal(await button(/^Víc/).count(), 0, 'no table of nothing');
  network.down = true;
  await writeHere();
  await reads(/jedno jídlo se ještě počítá/, '.left-counting');
  assert.deepEqual(await overview(), Object.fromEntries(['Energie', 'Tuky', 'Bílkoviny', 'Sacharidy', 'Cukry', 'Vláknina'].map((name) => [name, ['neví se', null]])));
  assert.equal(await text('.left-eaten'), 'Snědeno');
  network.down = false;
  await startOver();
});

await test('without the diet the same is there and nothing about limits', async () => {
  await eat();
  await partly();
  await changeProfile({ diet: { enabled: false } });
  await go('/');
  await page.reload();
  await settled();
  assert.match(await text('.left'), /aspoň(?: \| )?\s?1 020 \/ 2 000 kcal/);
  assert.deepEqual((await overview()).Tuky, ['aspoň 17', 'z 50 g']);
  assert.match(await row('Kuře s rýží'), /500 kcal \| 12:05 \| tuky 7 g, bílkoviny 45 g, sacharidy 55 g$/);
  assert.match(await row('Polévka s něčím'), /aspoň(?: \| )?\s?120 kcal \| 12:20 \| tuky aspoň 4 g, bílkoviny aspoň 5 g, sacharidy aspoň 12 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | aspoň 620 kcal');
  assert.doesNotMatch(await text('.day'), /limit|z 15 g/);
  assert.equal(await page.locator('.day .over').count(), 0);
  // Nobody knows the energy: the large number is no zero either.
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '12:40', meal: 'lunch', title: 'Čaj s něčím', items: [item('čaj', 250, 0, 0, 0, 0, 0, 0)], unknown: ['něco'], flags: [] });
  await fresh();
  assert.match(await row('Čaj s něčím'), /\| neví se \| energie \| 12:40 \| tuky neví se/);
  await api('DELETE', `/entries/${id}`);
});

await test('it fits the smallest phone, also with twice as large text', async () => {
  for (const isDiet of [false, true]) {
    await changeProfile({ diet: { enabled: isDiet } });
    for (const isLarge of [false, true]) {
      await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (q) => {
        await go('/', q);
        await button(/^Víc/, {}, q).click();
        await settled(q);
        const over = await q.evaluate(() => [...document.querySelectorAll('.day-top *, .meals *')].filter((one) => {
          const { left, right, width } = one.getBoundingClientRect();
          return width > 1 && !one.closest('svg') && (left < 0 || right > innerWidth + 0.5);
        }).map((one) => `${one.className} ${one.textContent}`));
        assert.deepEqual(over, [], `diet ${isDiet}, large ${isLarge}`);
        assert.equal(await q.evaluate(() => document.documentElement.scrollWidth), 320, `diet ${isDiet}, large ${isLarge}`);
      }, async (q) => {
        if (isLarge) await q.route('**/css/app.css', async (route) => {
          const answer = await route.fetch();
          await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 200%').replace('font: -apple-system-body;', '') });
        });
      });
    }
  }
});

await changeProfile(plain);
await end();
