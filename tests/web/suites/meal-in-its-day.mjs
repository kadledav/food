// The main values of a meal on its screen, next to the whole day with it, at
// once and without a tap. What nobody knows is never a zero there.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addPhotoEntry, analysed, changeProfile, go, openEntry, settled, button, dialogButton, noDialog, text, onAnotherPhone, online } = await start({ beforeEach: 'startOver' });

const LENTILS = { ...item('čočka', 300, 420, 24, 58, 9, 12, 14), saturated_fat: 1.2, sugars: 6, salt: 1.9 };
const PORRIDGE = { ...item('kaše', 300, 400, 15, 60, 6, 8, 7), saturated_fat: 1.5, sugars: 14, salt: 0.3 };
const SOUP = item('polévka', 250, 120, 5, 12, 4, 6, 2);
const table = (where = page) => where.getByRole('table', { name: 'Hlavní hodnoty jídla a dne' });
const plain = (one) => one.replace(/\u00a0/g, ' ').replace(/\s+/g, ' ').trim();
/** {name of the row: [the meal, the day]} as it is heard, in the order of the screen */
const rows = async () => Object.fromEntries((await table().locator('tbody tr').evaluateAll((all) => all.map((row) => [...row.cells].map((cell) => {
  const copy = cell.cloneNode(true);
  for (const one of copy.querySelectorAll('[aria-hidden]')) one.remove();
  // Each of them is read by itself.
  for (const one of copy.querySelectorAll('small')) one.prepend(' ');
  return copy.textContent;
})))).map(([name, ...cells]) => [plain(name), cells.map(plain)]));
const heads = async () => (await table().locator('thead th').allTextContents()).map(plain).slice(1);
const says = (wanted) => until(async () => assert.deepEqual(await rows(), wanted));
const bars = () => table().locator('.eaten-bar').evaluateAll((all) => all.map((one) => [one.closest('tr').cells[0].textContent, one.firstChild.style.width, one.classList.contains('over')]));
/** The page `q` with the text of the size that the person has chosen in the phone. */
const withText = (q, size) => q.route('**/css/app.css', async (route) => {
  const answer = await route.fetch();
  await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', `font-size: ${size}`).replace('font: -apple-system-body;', '') });
});
const topOf = async (locator) => (await locator.boundingBox()).y;

const { profile: plainProfile } = await api('GET', '/profile');
const withGoal = () => changeProfile({ height_cm: 178, birth_year: 1985, sex: 'male', activity: 'light', goal: 'keep', manual: { kcal: 2000, protein: 120, carbs: 230, fat: 60, fiber: 30 } });
/** So much protein of the day, against that goal. */
const ofGoal = (grams) => `${grams} ze 120 g`;
const withWeight = () => api('PUT', `/weights/${day()}`, { kg: 78, sure: true });

await test('what the meal had and what the whole day has with it, against the limit alone', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Kaše', [PORRIDGE]);
  const { id } = await addEntry(0, '12:00', 'lunch', 'Čočka', [LENTILS]);
  await openEntry(id);
  assert.deepEqual(await heads(), ['Tohle jídlo', 'Dnes']);
  await says({
    Energie: ['420 kcal 1 757 kJ', '820 kcal 3 431 kJ'], Bílkoviny: ['24 g', '39 g'], Sacharidy: ['58 g', '118 g'],
    'z toho cukry': ['6 g', '20 g'], Tuky: ['až 12 g', '20 z 50 g'],
  });
  assert.deepEqual(Object.keys(await rows()), ['Energie', 'Bílkoviny', 'Sacharidy', 'z toho cukry', 'Tuky']);
  assert.deepEqual(await bars(), [['Tuky', '40%', false]]);
  // Over what judges it and over what changes it.
  const top = await topOf(table());
  assert.ok(top > await topOf(page.getByText(/^Oběd, dnes/)));
  for (const below of [page.locator('.entry .verdict').first(), page.getByRole('heading', { name: 'Kolik z toho bylo' })]) assert.ok(top < await topOf(below));
});

await test('with a goal each value of the day is against it, the sugars never', async () => {
  await withGoal();
  await withWeight();
  await addEntry(0, '08:00', 'breakfast', 'Kaše', [PORRIDGE]);
  const { id } = await addEntry(0, '12:00', 'lunch', 'Čočka', [LENTILS]);
  await openEntry(id);
  await says({
    Energie: ['420 kcal 1 757 kJ', '820 ze 2 000 kcal 3 431 kJ'], Bílkoviny: ['24 g', '39 ze 120 g'], Sacharidy: ['58 g', '118 ze 230 g'],
    'z toho cukry': ['6 g', '20 g'], Tuky: ['až 12 g', '20 z 50 g'],
  });
  assert.deepEqual((await bars()).map(([name]) => name), ['Energie', 'Bílkoviny', 'Sacharidy', 'Tuky']);
});

await test('another portion changes both columns', async () => {
  const { id } = await addEntry(0, '12:00', 'lunch', 'Čočka', [LENTILS]);
  await addEntry(0, '08:00', 'breakfast', 'Kaše', [PORRIDGE]);
  await openEntry(id);
  await button('půlka porce').click();
  await until(async () => {
    const { Energie, Bílkoviny, 'z toho cukry': sugars, Tuky } = await rows();
    assert.deepEqual([Energie[0], Bílkoviny, sugars, Tuky[0]], ['210 kcal 879 kJ', ['12 g', ofGoal(27)], ['3 g', '17 g'], 'až 6 g']);
  });
});

await test('a weight that waits in the phone counts at once, also one of another meal, and all four values move with the slider', async () => {
  const { id } = await addEntry(0, '12:00', 'lunch', 'Čočka', [LENTILS, SOUP]);
  const other = await addEntry(0, '08:00', 'breakfast', 'Kaše', [PORRIDGE]);
  await openEntry(id);
  network.down = true;
  await button(/^čočka /).click();
  const slider = page.getByRole('slider', { name: 'Množství' });
  await slider.waitFor();
  const row = async () => (await text('.whole-meal')).replace(/\s*\|\s*/g, ' ');
  assert.equal(await row(), 'Celé jídlo Energie 540 kcal Bílkoviny 29 g Cukry aspoň 6 g Tuky až 18 g');
  await slider.evaluate((input) => { input.value = 150; input.dispatchEvent(new Event('input', { bubbles: true })); });
  assert.equal(await row(), 'Celé jídlo Energie 330 kcal Bílkoviny 17 g Cukry aspoň 3 g Tuky až 12 g');
  await dialogButton('Uložit').click();
  await noDialog();
  await until(async () => assert.deepEqual((await rows()).Bílkoviny, ['17 g', ofGoal(32)]));
  await page.evaluate(async (entry) => {
    const { knownEntry } = await import('/js/diary.js');
    await (await import('/js/weighed.js')).setGrams(knownEntry(entry), 0, 600);
  }, other.id);
  const all = { Bílkoviny: ['17 g', ofGoal(47)], 'z toho cukry': ['aspoň 3 g', 'aspoň 31 g'] };
  const isAll = async () => { const { Bílkoviny, 'z toho cukry': sugars } = await rows(); assert.deepEqual({ Bílkoviny, 'z toho cukry': sugars }, all); };
  await until(isAll);
  network.down = false;
  await online();
  await until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('amount').length), 0), 40_000);
  await settled();
  await until(isAll);
});

await test('unknown is no zero: sugars that nobody said, and a meal with something in it', async () => {
  const soup = await addEntry(0, '12:00', 'lunch', 'Polévka', [SOUP]);
  await openEntry(soup.id);
  await until(async () => assert.deepEqual((await rows())['z toho cukry'], ['neví se', 'neví se']));
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '12:20', meal: 'lunch', title: 'Čočka s něčím', items: [LENTILS], unknown: ['něco'], flags: [] });
  await openEntry(id);
  // Said once for the eyes, with each value for who listens.
  assert.deepEqual(await heads(), ['Tohle jídlo aspoň', 'Dnes aspoň']);
  await until(async () => {
    const { Energie, 'z toho cukry': sugars, Tuky } = await rows();
    assert.deepEqual([Energie[0], sugars, Tuky], ['aspoň 420 kcal 1 757 kJ', ['aspoň 6 g', 'aspoň 6 g'], ['aspoň 12 g', 'aspoň 18 z 50 g']]);
  });
  // The other meal is whole, only its day is not.
  await openEntry(soup.id);
  assert.deepEqual(await heads(), ['Tohle jídlo', 'Dnes aspoň']);
});

await test('a meal without values has no table of blanks, it comes with them', async () => {
  const failed = await addPhotoEntry({ note: 'odmitni to', time: '12:00', meal: 'lunch' });
  await analysed(failed.id);
  await go(`/entries/${day()}/${failed.id}`);
  await page.getByText(/Bez hodnot/).first().waitFor();
  assert.equal(await table().count(), 0);
  const tea = await api('POST', '/entries', { key: newKey(), date: day(), time: '12:20', meal: 'lunch', title: 'Čaj s něčím', items: [item('čaj', 250, 0, 0, 0, 0, 0, 0)], unknown: ['něco'], flags: [] });
  await openEntry(tea.id);
  await page.getByText(/Nezapočítané/).first().waitFor();
  assert.equal(await table().count(), 0);
  const { id, revision } = await analysed((await addPhotoEntry({ hue: 90, time: '12:25', meal: 'lunch' })).id);
  await openEntry(id);
  await table().waitFor();
  // While it is put right the former values hold, and it is said over them.
  await api('POST', `/entries/${id}/analyse`, { revision, correction: 'bylo to na másle' });
  await go('/');
  await openEntry(id);
  const waiting = page.getByText(/Zatím platí původní hodnoty/);
  await waiting.waitFor();
  assert.ok(await topOf(waiting) < await topOf(table()));
});

await test('on another day it is about that day', async () => {
  const { id } = await addEntry(-3, '12:00', 'lunch', 'Čočka', [LENTILS]);
  await addEntry(-3, '18:00', 'dinner', 'Kaše', [PORRIDGE]);
  await addEntry(0, '08:00', 'breakfast', 'Polévka', [SOUP]);
  await go(`/entries/${day(-3)}/${id}`);
  await table().waitFor();
  assert.deepEqual(await heads(), ['Tohle jídlo', 'Ten den']);
  await until(async () => assert.deepEqual((await rows()).Tuky, ['až 12 g', '20 z 50 g']));
});

/** What the screen of today says about the day: as the second column of the table, and how much fat is left. */
const today = async () => {
  const said = await page.locator('.eaten .values > div').evaluateAll((all) => all.map((one) => [...one.children].map((cell) => {
    const copy = cell.cloneNode(true);
    for (const hidden of copy.querySelectorAll('[aria-hidden]')) hidden.remove();
    for (const small of copy.querySelectorAll('small')) small.prepend(' ');
    return copy.textContent;
  })));
  const { Energie, Bílkoviny, Sacharidy, Cukry, Tuky } = Object.fromEntries(said.map(([name, ...rest]) => [plain(name), plain(rest.join(' '))]));
  return { values: [Energie, Bílkoviny, Sacharidy, Cukry, Tuky], left: plain(await page.locator('.left-amount').innerText()).match(/\d+ g/)[0] };
};
/** The same of the day, as the meal says it. */
const here = async () => ({
  values: Object.values(await rows()).map(([, ofDay]) => ofDay),
  left: plain(await page.locator('.impact').innerText()).match(/dnes zbývá (?:nejvýš )?(\d+ g)/)[1],
});
const waiting = () => page.evaluate(async () => (await import('/js/queue.js')).unsent('meal', 'again', 'takeback').map(({ kind, state, problem }) => `${kind} ${state} ${problem}`).join());
const withTwo = async () => {
  const porridge = await addEntry(0, '08:00', 'breakfast', 'Kaše', [PORRIDGE]);
  const lentils = await addEntry(0, '12:00', 'lunch', 'Čočka', [LENTILS]);
  await go('/');
  await page.locator('.meal').nth(1).waitFor();
  return { porridge, lentils };
};
/** Writes the porridge once more, the way a repeated meal is. */
const repeat = ({ id, title, totals }) => page.evaluate(async ([entry, name, values, date]) => {
  const { send } = await import('/js/queue.js');
  await send({ kind: 'again', source: { entry }, title: name, totals: values, factor: null, flags: [], unknown: false, moment: { date, time: '15:00', meal: 'afternoon_snack' } });
}, [id, title, totals, day()]);

await test('a meal repeated without a signal counts as on the screen of the day, and stays there when it is sent', async () => {
  const { porridge, lentils } = await withTwo();
  network.down = true;
  await repeat(porridge);
  await until(async () => assert.match((await today()).values[0], /^1 220 /));
  const ofDay = await today();
  await openEntry(lentils.id);
  await until(async () => assert.deepEqual(await here(), ofDay));
  assert.deepEqual([ofDay.values.at(-1), ofDay.left, (await rows()).Energie[0]], ['28 z 50 g', '22 g', '420 kcal 1 757 kJ']);
  await button(/^čočka /).click();
  await page.getByRole('slider', { name: 'Množství' }).waitFor();
  assert.match(plain(await page.locator('dialog .impact').innerText()), /dnes zbývá 22 g/);
  await dialogButton('Zrušit').click();
  await noDialog();
  // The day is not read again, so only what was sent can say it.
  network.rule('GET', /^\/api\/days/, 'hold', 99);
  network.down = false;
  await online();
  await until(async () => assert.equal(await waiting(), ''), 40_000);
  assert.deepEqual(await here(), ofDay);
  network.clear();
});

await test('a meal without values that waits in the phone makes the day "aspoň" here too', async () => {
  const { lentils } = await withTwo();
  network.down = true;
  await page.evaluate(async (date) => (await import('/js/queue.js')).send({ kind: 'meal', note: 'něco malého', moment: { date, time: '15:00', meal: 'afternoon_snack' } }), day());
  await until(async () => assert.match((await today()).values[0], /^aspoň 820 /));
  const ofDay = await today();
  await openEntry(lentils.id);
  await until(async () => assert.deepEqual(await here(), ofDay));
  assert.deepEqual(await heads(), ['Tohle jídlo', 'Dnes aspoň']);
  network.clear();
});

await test('another meal deleted without a signal is not in the day here either, nor when the server has deleted it', async () => {
  const { porridge, lentils } = await withTwo();
  network.down = true;
  await openEntry(porridge.id);
  await button('Smazat záznam').click();
  await page.locator('.eaten').waitFor();
  await until(async () => assert.match((await today()).values[0], /^420 /));
  const ofDay = await today();
  await openEntry(lentils.id);
  await until(async () => assert.deepEqual(await here(), ofDay));
  network.rule('GET', /^\/api\/days/, 'hold', 99);
  network.down = false;
  await online();
  await until(async () => assert.equal(await waiting(), ''), 40_000);
  assert.deepEqual(await here(), ofDay);
  network.clear();
});

await test('a meal that is just being deleted stands there alone, without a word about the day it is no more in', async () => {
  const { lentils } = await withTwo();
  network.down = true;
  await openEntry(lentils.id);
  await button('Smazat záznam').click();
  await page.locator('.eaten').waitFor();
  await openEntry(lentils.id);
  const alone = page.getByRole('table', { name: 'Hlavní hodnoty jídla', exact: true });
  await alone.waitFor();
  assert.deepEqual((await alone.locator('thead th').allTextContents()).map(plain).slice(1), ['Tohle jídlo']);
  assert.deepEqual((await alone.locator('tbody tr').evaluateAll((all) => all.map((row) => row.cells.length))), [2, 2, 2, 2, 2]);
  assert.equal(await page.locator('.entry .impact').count(), 0);
  assert.doesNotMatch(await page.locator('.entry').innerText(), /dnes zbývá/);
  await button(/^čočka /).click();
  await page.getByRole('slider', { name: 'Množství' }).waitFor();
  assert.match(await text('.whole-meal'), /420/);
  assert.equal(await page.locator('dialog .impact').count(), 0);
  await dialogButton('Zrušit').click();
  await noDialog();
  network.clear();
});

await test('a portion that was saved counts in the day at once, before the day is read again', async () => {
  const { lentils } = await withTwo();
  await openEntry(lentils.id);
  await settled();
  network.rule('GET', /^\/api\/days/, 'hold', 99);
  await button('půlka porce').click();
  await until(async () => assert.deepEqual((await rows()).Tuky, ['až 6 g', '14 z 50 g']));
  assert.equal((await here()).left, '36 g');
  network.clear();
});

await test('what comes to another meal meanwhile is drawn at once, without a lost tap or focus', async () => {
  const { porridge, lentils } = await withTwo();
  await openEntry(lentils.id);
  await settled();
  network.rule('GET', /^\/api\/days/, 'hold', 99);
  const change = page.locator('.entry').getByRole('button', { name: /^Změnit/ }).first();
  await change.focus();
  const box = await change.boundingBox();
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await repeat(porridge);
  await until(async () => assert.equal(await waiting(), ''));
  await page.mouse.up();
  await page.getByRole('dialog').waitFor();
  await page.keyboard.press('Escape');
  await noDialog();
  await until(async () => assert.deepEqual((await rows()).Tuky, ['až 12 g', '28 z 50 g']));
  await change.focus();
  await repeat(porridge);
  await until(async () => assert.deepEqual((await rows()).Tuky, ['až 12 g', '36 z 50 g']));
  await until(async () => assert.equal(await waiting(), ''));
  // Asked in one step: each draw makes a new button, so one that was found a moment ago may be the former one.
  assert.equal(await page.evaluate(() => document.activeElement.closest('.entry') && document.activeElement.textContent), 'Změnit');
  network.clear();
});

await test('over the limit only the fat is red, more than a goal is not', async () => {
  const { id } = await addEntry(0, '12:00', 'lunch', 'Smažený sýr', [item('smažený sýr', 400, 2400, 130, 60, 50, 64, 1)]);
  await openEntry(id);
  await table().waitFor();
  assert.deepEqual((await rows()).Tuky, ['až 64 g', '64 z 50 g']);
  assert.deepEqual((await bars()).filter(([, , isOver]) => isOver), [['Tuky', '100%', true]]);
  assert.equal(await page.locator('.impact .butter.over').count(), 1);
});

await test('without the diet the fat is the likely one, against the goal and never red; without a goal no bars', async () => {
  await changeProfile({ diet: { enabled: false } });
  const { id } = await addEntry(0, '12:00', 'lunch', 'Smažený sýr', [item('smažený sýr', 400, 2400, 130, 60, 62, 70, 1)]);
  await openEntry(id);
  await table().waitFor();
  assert.deepEqual((await rows()).Tuky, ['62 g', '62 ze 60 g']);
  assert.equal(await page.locator('.entry .over, .entry .butter').count(), 0);
  await changeProfile(plainProfile);
  await changeProfile({ diet: { enabled: false } });
  await openEntry(id);
  await until(async () => assert.deepEqual((await rows()).Energie, ['2 400 kcal 10 042 kJ', '2 400 kcal 10 042 kJ']));
  assert.deepEqual(await bars(), []);
  await changeProfile(plainProfile);
});

await test('with large text it is still seen that it is "aspoň"', async () => {
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '12:20', meal: 'lunch', title: 'Čočka s něčím', items: [LENTILS], unknown: ['něco'], flags: [] });
  for (const [width, height, size] of [[402, 874, '28px'], [320, 568, '200%']]) {
    await onAnotherPhone({ viewport: { width, height }, serviceWorkers: 'block' }, async (q) => {
      await go(`/entries/${day()}/${id}`, q);
      await table(q).waitFor();
      const seen = await q.evaluate(() => {
        const head = document.querySelector('.in-day thead');
        return getComputedStyle(head).display === 'none'
          ? [...document.querySelector('.in-day tbody tr').querySelectorAll('td')].map((one) => getComputedStyle(one, '::before').content)
          : [...head.querySelectorAll('th')].slice(1).map((one) => one.innerText);
      });
      assert.deepEqual(seen.map((one) => /aspoň/.test(one)), [true, true], `${width} ${size}: ${seen}`);
    }, (q) => withText(q, size));
  }
});

await test('all of it is on the first screen of the iPhone, and it fits the smallest one with the largest text', async () => {
  await withGoal();
  const { id } = await addPhotoEntry({ hue: 90, time: '12:00', meal: 'lunch', title: 'Smažený sýr', items: [item('smažený sýr', 400, 1940, 130, 160, 50, 64, 1)] });
  for (const [width, height, size] of [[402, 874, null], [375, 667, null], [320, 568, null], [402, 874, '150%'], [402, 874, '28px'], [320, 568, '200%']]) {
    await onAnotherPhone({ viewport: { width, height }, serviceWorkers: 'block' }, async (q) => {
      await go(`/entries/${day()}/${id}`, q);
      await table(q).waitFor();
      await settled(q);
      const found = await q.evaluate(() => {
        const box = document.querySelector('.in-day').getBoundingClientRect();
        const outside = [...document.querySelectorAll('.in-day *')].filter((one) => {
          const { left, right, width } = one.getBoundingClientRect();
          return width > 1 && (left < box.left || right > box.right + 0.5);
        });
        return { bottom: box.bottom, edge: document.querySelector('.bar').getBoundingClientRect().top, outside: outside.map((one) => one.textContent), width: document.documentElement.scrollWidth };
      });
      assert.deepEqual([found.outside, found.width], [[], width], `${width} ${size}`);
      if (height === 874 && !size) assert.ok(found.bottom <= found.edge, `${found.bottom} of ${found.edge}`);
    }, (q) => size && withText(q, size));
  }
});

await end();
