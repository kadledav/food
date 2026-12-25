// The values of a meal and of a day as a label has them. What nobody knows is
// never a zero and a sum with it says so.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addEntry, entries, go, goAnew, fresh, leaveBy, button, text, settled, onAnotherPhone, online,
} = await start({ beforeEach: 'startOver' });

const SHOTS = process.env.FOOD_SHOTS;
const table = (where = page) => where.locator('table.nutrition');
/** {name of the row: [its cells]} */
const rows = async (where = page) => Object.fromEntries((await table(where).locator('tbody tr').evaluateAll((all) => all.map((row) => [...row.cells].map((cell) => cell.innerText.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' ').trim()))))
  .map(([name, ...cells]) => [name, cells]));
const heads = async () => (await table().locator('thead th').allInnerTexts()).map((one) => one.replace(/\u00a0/g, ' ').trim());
const says = (wanted) => until(async () => {
  const all = await rows();
  for (const [name, cells] of Object.entries(wanted)) assert.deepEqual(all[name], cells, name);
});
const open = async ({ id }, date = day()) => {
  await go(`/zaznam/${date}/${id}`);
  await table().waitFor();
};
const unfold = async (where = page) => {
  await where.getByText('Výživové hodnoty dne').click();
  await table(where).waitFor({ state: 'visible' });
};
const known = (values, saturated_fat, sugars, salt) => ({ ...values, saturated_fat, sugars, salt });
const CHEESE = known(item('eidam', 50, 170, 13, 1, 12.5, 14, 0), 8, 0.5, 0.95);
const BREAD = known(item('chléb', 100, 250, 8, 50, 1.5, 1.5, 5), 0.3, 2, 1.2);
const SOUP = item('polévka', 250, 120, 5, 12, 4, 6, 2);
const LABEL = ['Energie', 'Tuky', 'z toho nasycené', 'z toho nenasycené', 'Sacharidy', 'z toho cukry', 'Vláknina', 'Bílkoviny', 'Sůl'];

await test('a meal in the order of a label, eaten and in 100 g', async () => {
  await open(await addEntry(0, '08:00', 'breakfast', 'Chléb s eidamem', [BREAD, CHEESE]));
  assert.deepEqual(Object.keys(await rows()), LABEL);
  assert.deepEqual(await heads(), ['Hodnota', 'Celkem 150 g', 'Ve 100 g']);
  await says({
    Energie: ['1 757 kJ / 420 kcal', '1 172 kJ / 280 kcal'], Tuky: ['14 až 16 g', '9,3 až 10 g'],
    'z toho nasycené': ['8,3 g', '5,5 g'], 'z toho nenasycené': ['asi 5,7 až 7,2 g', 'asi 3,8 až 4,8 g'],
    Sacharidy: ['51 g', '34 g'], 'z toho cukry': ['2,5 g', '1,7 g'], Vláknina: ['5 g', '3,3 g'], Bílkoviny: ['21 g', '14 g'], Sůl: ['2,2 g', '1,4 g'],
  });
  // For who listens: a table with names of its rows and columns.
  assert.equal(await page.getByRole('table', { name: 'Výživové hodnoty' }).count(), 1);
  assert.equal(await page.getByRole('rowheader', { name: 'Sůl' }).count(), 1);
  assert.equal(await page.getByRole('columnheader', { name: /^Ve 100/ }).count(), 1);
});

await test('what is not known is said, never a zero', async () => {
  await open(await addEntry(0, '08:00', 'breakfast', 'Polévka', [SOUP]));
  await says({ 'z toho nasycené': ['neví se', 'neví se'], 'z toho nenasycené': ['neví se', 'neví se'], 'z toho cukry': ['neví se', 'neví se'], Sůl: ['neví se', 'neví se'] });
  await open(await addEntry(0, '09:00', 'morning_snack', 'Polévka s chlebem', [SOUP, BREAD]));
  await says({ Tuky: ['5,5 až 7,5 g', '1,6 až 2,1 g'], 'z toho nasycené': ['aspoň 0,3 g', 'neví se'], 'z toho nenasycené': ['nejvýš 7,2 g', 'nejvýš 2,1 g'], Sůl: ['aspoň 1,2 g', 'aspoň 0,34 g'] });
  // Something in it has no values at all: then no number is all of it, and nobody knows its weight.
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '10:00', meal: 'morning_snack', title: 'Chléb s něčím', items: [BREAD], unknown: ['něco'] });
  await open({ id });
  assert.equal((await heads()).length, 2);
  await says({ Energie: ['aspoň 1 046 kJ / 250 kcal'], Tuky: ['aspoň 1,5 g'], 'z toho nasycené': ['aspoň 0,3 g'], 'z toho nenasycené': ['aspoň 1,2 g'], Sůl: ['aspoň 1,2 g'] });
});

await test('grams and millilitres together have no hundred, a drink has millilitres', async () => {
  const milk = { ...known(item('mléko', 200, 94, 7, 10, 3, 3, 0), 2, 10, 0.2), unit: 'ml' };
  await open(await addEntry(0, '08:00', 'breakfast', 'Mléko', [milk]));
  assert.deepEqual(await heads(), ['Hodnota', 'Celkem 200 ml', 'Ve 100 ml']);
  await says({ Sůl: ['0,2 g', '0,1 g'] });
  await open(await addEntry(0, '09:00', 'breakfast', 'Mléko a chléb', [milk, BREAD]));
  assert.deepEqual(await heads(), ['Hodnota', 'Celkem']);
});

await test('another portion changes all of it, the hundred stays', async () => {
  await open(await addEntry(0, '08:00', 'breakfast', 'Chléb s eidamem', [BREAD, CHEESE]));
  await button('půlka porce').click();
  await says({ Energie: ['879 kJ / 210 kcal', '1 172 kJ / 280 kcal'], 'z toho cukry': ['1,3 g', '1,7 g'], Bílkoviny: ['11 g', '14 g'] });
  const [{ totals }] = await entries();
  assert.ok(Math.abs(totals.sugars - 1.25) < 0.06 && Math.abs(totals.salt - 1.08) < 0.02, JSON.stringify(totals));
});

await test('the day has the same table, folded under the meals', async () => {
  await fresh();
  assert.equal(await page.getByText('Výživové hodnoty dne').count(), 0, 'nothing was eaten yet');
  await addEntry(0, '08:00', 'breakfast', 'Chléb', [BREAD]);
  await addEntry(0, '09:00', 'morning_snack', 'Eidam', [CHEESE]);
  await fresh();
  assert.equal(await table().isVisible(), false);
  const places = await page.evaluate(() => ['.day-nutrition', '.meal'].map((one) => Math.max(...[...document.querySelectorAll(one)].map((element) => element.getBoundingClientRect().top))));
  assert.ok(places[0] > places[1], 'under the meals');
  await unfold();
  assert.deepEqual(Object.keys(await rows()), LABEL);
  await says({ Energie: ['1 757 kJ / 420 kcal'], 'z toho nasycené': ['8,3 g'], Sůl: ['2,2 g'] });
  // One more meal says what is not known, and the table stays open.
  await addEntry(0, '10:00', 'morning_snack', 'Polévka', [SOUP]);
  await page.evaluate(() => { document.dispatchEvent(new Event('visibilitychange')); });
  await says({ 'z toho nasycené': ['aspoň 8,3 g'], 'z toho nenasycené': ['nejvýš 13 g'] });
  assert.equal(await table().isVisible(), true);
  await addEntry(-1, '10:00', 'morning_snack', 'Polévka', [SOUP]);
  await go(`/den/${day(-1)}`);
  await unfold();
  await says({ Tuky: ['4 až 6 g'], Sůl: ['neví se'] });
});

await test('exactly at the limit the table says the same as the head of the day', async () => {
  // Added up one by one in the browser they are 50.00000000000001.
  for (const [index, fat] of [12.8, 19.6, 17.6].entries()) await addEntry(0, `0${index}:10`, 'breakfast', `Jídlo ${index}`, [item('jídlo', 300, 400, 20, 30, fat)]);
  await fresh();
  assert.match(await text('.left'), /Snědeno 50 z 50 g/);
  await unfold();
  await says({ Tuky: ['50 g'] });
});

await test('water and something nobody knows: no zero as if it were the least', async () => {
  const water = known(item('voda', 300, 0, 0, 0, 0, 0, 0), 0, 0, 0);
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '08:00', meal: 'breakfast', title: 'Voda a něco', items: [water], unknown: ['něco'] });
  const nothing = Object.fromEntries(LABEL.map((name) => [name, ['neví se']]));
  await open({ id });
  await says(nothing);
  await fresh();
  await unfold();
  await says(nothing);
  // All the fat that is known is saturated, so nothing is known of the other one.
  await addEntry(0, '09:00', 'breakfast', 'Tuk', [known(item('tuk', 10, 45, 0, 0, 5, 5, 0), 5, 0, 0)]);
  await fresh();
  await unfold();
  await says({ Energie: ['aspoň 188 kJ / 45 kcal'], 'z toho nasycené': ['aspoň 5 g'], 'z toho nenasycené': ['neví se'] });
});

await test('a range and something nobody knows: never less than the head of the day', async () => {
  const entry = { date: day(), time: '08:00', meal: 'breakfast', title: 'Guláš s něčím', items: [item('guláš', 300, 600, 30, 20, 45, 60)], unknown: ['něco'] };
  const { id } = await api('POST', '/entries', { key: newKey(), ...entry });
  await open({ id });
  await says({ Tuky: ['aspoň 45 až 60 g'] });
  await fresh();
  assert.match(await text('.left'), /Snědeno 60 z 50 g/);
  await unfold();
  await says({ Tuky: ['aspoň 45 až 60 g'] });

  const { width, height } = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 568 });
  await settled();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 320), 'it fits the smallest phone');
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/den-rozsah-320.png`, fullPage: true });
  await page.setViewportSize({ width, height });

  // One that only waits in this phone, and its fat may also be none.
  await api('DELETE', `/entries/${id}`);
  await fresh();
  network.down = true;
  await page.evaluate(async (date) => {
    const { send } = await import('/js/queue.js');
    const values = { kcal: 90, protein: 1, carbs: 20, fat: 0, fat_high: 3, fiber: 1 };
    const food = { title: 'Kaše s něčím', flags: [], unknown: ['něco'], items: [{ name: 'kaše', grams: 100, ...values }] };
    await send({ kind: 'again', source: {}, title: food.title, totals: values, unknown: food.unknown, food, factor: 1, flags: [], moment: { date, time: '09:00', meal: 'morning_snack' } });
  }, day());
  assert.match(await text('.left'), /Snědeno 3 z 50 g/);
  await unfold();
  await says({ Tuky: ['aspoň 0 až 3 g'] });
  network.down = false;
  await online();
  await until(async () => assert.equal((await entries()).length, 1));
  await settled();
  assert.match(await text('.left'), /Snědeno 3 z 50 g/);
  await says({ Tuky: ['aspoň 0 až 3 g'] });
});

await test('a tap is not lost when the day is drawn again under the finger', async () => {
  const { id, revision, items } = await addEntry(0, '08:00', 'breakfast', 'Chléb', [BREAD]);
  await fresh();
  const place = await page.getByText('Výživové hodnoty dne').boundingBox();
  await page.mouse.move(place.x + place.width / 2, place.y + place.height / 2);
  await page.mouse.down();
  // The same height, so the finger is still over it.
  await api('PUT', `/entries/${id}`, { revision, date: day(), time: '08:00', meal: 'breakfast', title: 'Rohlík', flags: [], items });
  await online();
  await page.getByText('Rohlík').first().waitFor();
  await page.mouse.up();
  await table().waitFor({ state: 'visible' });
});

await test('without a signal the added fat and a repeated meal count too, also one kept by an older version', async () => {
  const bread = await addEntry(0, '08:00', 'breakfast', 'Chléb', [BREAD]);
  await fresh();
  await open(bread);
  await page.getByRole('button', { name: /^Tuk navíc/ }).first().waitFor();
  network.down = true;
  await button(/^Tuk navíc/).first().click();
  await button('Lžíce 10 g').click();
  await says({ Tuky: ['12 g', '10 g'], 'z toho nasycené': ['1,7 g', '1,5 g'], 'z toho cukry': ['2 g', '1,8 g'], Sůl: ['1,2 g', '1,1 g'] });
  await go('/');
  await page.evaluate(async (date) => {
    const { send } = await import('/js/queue.js');
    const values = { kcal: 100, protein: 1, carbs: 20, fat: 2, fat_high: 3, fiber: 1 };
    const food = { title: 'Sušenka', flags: [], unknown: [], items: [{ name: 'sušenka', grams: 25, ...values }] };
    await send({ kind: 'again', source: {}, title: 'Sušenka', totals: values, food, factor: 1, flags: [], moment: { date, time: '09:00', meal: 'morning_snack' } });
  }, day());
  await unfold();
  await says({ Tuky: ['14 až 15 g'], 'z toho nasycené': ['aspoň 1,7 g'], Sůl: ['aspoň 1,2 g'] });
  network.down = false;
  await online();
  await until(async () => assert.equal((await entries()).length, 2));
  const biscuit = (await entries()).find(({ title }) => title === 'Sušenka');
  assert.equal(biscuit.items[0].sugars, null);
  await settled();
  await says({ Tuky: ['14 až 15 g'], 'z toho nasycené': ['aspoň 1,7 g'], Sůl: ['aspoň 1,2 g'] });
});

await test('by hand they may stay empty, and less fat asks for nothing more', async () => {
  const entry = await addEntry(0, '08:00', 'breakfast', 'Eidam', [CHEESE]);
  await goAnew(`/zaznam/${day()}/${entry.id}/upravit`);
  await button('Hodnoty').click();
  const saturated = page.getByLabel('Z toho nasycené (g)');
  assert.equal(await saturated.inputValue(), '8');
  assert.equal(await page.getByLabel('Sůl (g)').inputValue(), '0,95');
  await page.getByLabel('Tuky (g)').fill('5');
  await page.getByLabel('Sůl (g)').fill('');
  await until(async () => assert.equal(await saturated.inputValue(), ''));
  await leaveBy(button('Uložit'));
  const [{ items: [cheese] }] = await entries();
  assert.deepEqual([cheese.fat, cheese.saturated_fat, cheese.sugars, cheese.salt], [5, null, 0.5, null]);
  // What the person has written themselves is said to be wrong.
  await open(entry);
  await goAnew(`/zaznam/${day()}/${entry.id}/upravit`);
  await button('Hodnoty').click();
  await saturated.fill('9');
  await button('Uložit').click();
  await page.getByText('Nasycených tuků nemůže být víc než všech tuků.').waitFor();
  await saturated.fill('3');
  await leaveBy(button('Uložit'));
  assert.equal((await entries())[0].items[0].saturated_fat, 3);
});

await test('two windows with another salt: the later one hears about it', async () => {
  const { id, revision, date, time, meal, title, items } = await addEntry(0, '08:00', 'breakfast', 'Eidam', [CHEESE]);
  await goAnew(`/zaznam/${day()}/${id}/upravit`);
  await button('Hodnoty').click();
  await api('PUT', `/entries/${id}`, { revision, date, time, meal, title, flags: [], items: [{ ...items[0], salt: 0.98 }] });
  await page.getByLabel('Sůl (g)').fill('0,96');
  await button('Uložit').click();
  await page.getByText('Mezitím se to změnilo jinde.').waitFor({ timeout: 5000 });
  await leaveBy(button('Uložit'));
  assert.equal((await entries())[0].items[0].salt, 0.96);
});

await test('it fits the smallest phone with the largest text, in both themes', async () => {
  const entry = await addEntry(0, '08:00', 'breakfast', 'Polévka s chlebem', [SOUP, BREAD, { ...known(item('dort', 1100, 3900, 50, 420, 210, 260, 20), 112.5, 300, 3.3) }]);
  for (const [name, options, size] of [['402', {}, null], ['320', { viewport: { width: 320, height: 568 } }, null], ['320-velke', { viewport: { width: 320, height: 568 } }, '200%']]) {
    for (const colorScheme of ['light', 'dark']) {
      await onAnotherPhone({ colorScheme, serviceWorkers: 'block', ...options }, async (q) => {
        for (const where of [`/zaznam/${day()}/${entry.id}`, '/']) {
          await go(where, q);
          if (where === '/') await unfold(q);
          await table(q).scrollIntoViewIfNeeded();
          await settled(q);
          const over = await q.evaluate(() => [...document.querySelectorAll('table.nutrition, table.nutrition *')].filter((one) => {
            const { left, right, width } = one.getBoundingClientRect();
            return width > 1 && (left < 0 || right > innerWidth + 0.5);
          }).map((one) => one.outerHTML));
          assert.deepEqual(over, [], `${name} ${colorScheme} ${where}`);
          const ends = await q.evaluate(() => [...document.querySelectorAll('table.nutrition tbody tr')].map((row) => Math.round(row.lastElementChild.getBoundingClientRect().right)));
          assert.equal(new Set(ends).size, 1, 'one edge of the numbers');
          if (size) assert.ok(await q.evaluate(() => parseFloat(getComputedStyle(document.documentElement).fontSize)) >= 32, 'the text is large');
          if (SHOTS) await q.screenshot({ path: `${SHOTS}/${where === '/' ? 'den' : 'jidlo'}-${name}-${colorScheme}.png`, fullPage: true });
        }
      }, async (q) => {
        if (size) await q.route('**/css/app.css', async (route) => {
          const answer = await route.fetch();
          await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', `font-size: ${size}`).replace('font: -apple-system-body;', '') });
        });
      });
    }
  }
  assert.ok(await text('.day'));
});

await end();
