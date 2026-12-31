// "Přehled": what a usual day had, all values with their goals, which of them
// the chart shows, and what the energy came from. What nobody knows is never
// a low number.

import assert from 'node:assert/strict';

import { until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, addEntry, changeProfile, go, button, text, settled, onAnotherPhone } = await start();

const plain = (words) => words.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' ').trim();
/** {name of the row: [the average, the goal]} */
const rows = async () => Object.fromEntries((await page.locator('.averages table tbody tr').evaluateAll((all) => all.map((row) => [...row.cells].map((cell) => cell.innerText))))
  .map(([name, ...cells]) => [plain(name), cells.map(plain)]));
const picker = () => page.getByLabel('Hodnota v grafu');
const course = () => text('.course');
const show = async (length = 'Týden') => {
  await go('/x');
  await go('/prehled');
  await button(length).click();
  await settled();
};

const known = (values, saturated_fat, sugars, salt) => ({ ...values, saturated_fat, sugars, salt });
/** 800 kcal, 100 g of carbohydrates and 35 g of protein; the fat is 20 g, 25 g at most. */
const half = () => item('kuře s rýží', 400, 800, 35, 100, 20, 25, 10);
const saying = () => known(half(), 5, 10, 1.5);
const wholeDay = async (ago, ...halves) => {
  await addEntry(-ago, '12:00', 'lunch', 'Kuře s rýží', [halves[0]]);
  await addEntry(-ago, '18:30', 'dinner', 'Kuře s rýží', [halves[1] ?? halves[0]]);
};

await changeProfile({ manual: { kcal: 1800, protein: 90, carbs: 220, fiber: 25 }, diet: { enabled: true } });

await test('two whole days make no averages and no shares', async () => {
  await wholeDay(1, saying());
  await wholeDay(2, saying());
  // Today and a day with a dinner only are not whole.
  await wholeDay(0, saying());
  await addEntry(-5, '18:00', 'dinner', 'Smažený sýr', [item('smažený sýr', 200, 700, 20, 10, 60)]);
  await show();
  assert.match(await text('.balance'), /Zapsané celé jsou jen 2 dny ze 7, průměr by nic neřekl\./);
  assert.equal(await page.locator('.averages table, .energy-from').count(), 0);
});

await test('five values with their goals, the rest one tap away', async () => {
  await wholeDay(3, saying());
  await show();
  assert.deepEqual(await rows(), {
    Energie: ['6 694 kJ / 1 600 kcal', '1 800 kcal'],
    Tuky: ['40 až 50 g', 'limit 50 g'],
    Sacharidy: ['200 g', '220 g'],
    Vláknina: ['20 g', '25 g'],
    Bílkoviny: ['70 g', '90 g'],
  });
  assert.match(await text('.balance'), /Tři celé dny, bez dneška\./);
  // By the keyboard: a click gives no focus in WebKit.
  await button('Všechny hodnoty').focus();
  await page.keyboard.press('Enter');
  const all = await rows();
  assert.deepEqual(Object.keys(all), ['Energie', 'Tuky', 'z toho nasycené', 'Sacharidy', 'z toho cukry', 'Vláknina', 'Bílkoviny', 'Sůl']);
  assert.deepEqual([all['z toho nasycené'], all['z toho cukry'], all['Sůl']], [['10 g', ''], ['20 g', ''], ['3 g', '']]);
  assert.doesNotMatch(await text('.averages'), /Aspoň|neznáme/);
  // The focus stays, and the choice holds in the other periods.
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Méně hodnot');
  await button('Měsíc').click();
  await settled();
  assert.equal(Object.keys(await rows()).length, 8);
  await button('Méně hodnot').click();
  assert.equal(Object.keys(await rows()).length, 5);
});

await test('the shares of energy are told, not judged', async () => {
  await show();
  const words = await text('.energy-from');
  assert.match(words, /^Z čeho byla energie \| tuk 23 %,[ |]*sacharidy 50 %,[ |]*bílkoviny 17 %,[ |]*ostatní 10 %/);
  assert.match(words, /EFSA 45 až 60 % ze sacharidů a 20 až 35 % z tuku\. Při dietě platí limit od lékaře a méně než 20 % z tuku není chyba\. Ostatní je vláknina, alkohol a nepřesnost odhadu\.$/);
  // Above the weight, in the card of the averages.
  assert.equal(await page.locator('.averages .energy-from').count(), 1);
  assert.equal(await page.locator('.energy-from').locator('.error, .chart-over').count(), 0);
});

await test('the chart shows the chosen value, one chart for all', async () => {
  assert.equal(await picker().inputValue(), 'fat');
  assert.match(await course(), /limit 50 g/);
  const chartLabel = () => page.locator('.course .chart-columns').getAttribute('aria-label').then(plain);
  for (const [name, label, day] of [
    ['Energie', /^Energie po dnech, cíl 1 800 kcal/, /1 600 kcal/],
    ['Sacharidy', /^Sacharidy po dnech, cíl 220 g/, /200 g sacharidů/],
    ['Bílkoviny', /^Bílkoviny po dnech, cíl 90 g/, /70 g bílkovin/],
    ['Vláknina', /^Vláknina po dnech, cíl 25 g/, /20 g vlákniny/],
    ['Nasycené tuky', /^Nasycené tuky po dnech/, /10 g nasycených tuků/],
    ['Cukry', /^Cukry po dnech/, /20 g cukrů/],
    ['Sůl', /^Sůl po dnech/, /3 g soli/],
  ]) {
    await picker().selectOption(name);
    assert.match(await chartLabel(), label, name);
    assert.match(await course(), day, `${name}: ${await course()}`);
    assert.equal(await page.locator('.course .chart-columns').count(), 1, name);
    // Only the fat has a limit to be over.
    await until(async () => assert.ok(await page.locator('.course .chart-column').count() > 0, name));
    assert.equal(await page.locator('.course .chart-over').count(), 0, name);
  }
  // It holds in the other periods as well.
  await button('Čtvrt roku').click();
  await settled();
  assert.equal(await picker().inputValue(), 'salt');
  assert.match(await chartLabel(), /^Sůl po týdnech/);
});

await test('an account without the diet begins with the energy', async () => {
  await changeProfile({ diet: { enabled: false } });
  await show();
  assert.equal(await picker().inputValue(), 'kcal');
  assert.doesNotMatch(await text('.overview'), /limit|lékaře a/);
  assert.match((await rows()).Tuky[1], /^\d+ g$/);
  await changeProfile({ diet: { enabled: true } });
});

await test('older entries: an average only of the days that say it', async () => {
  for (const ago of [4, 6]) await wholeDay(ago, half());
  await show();
  await button('Všechny hodnoty').click();
  let all = await rows();
  assert.equal(all['Sůl'][0], '3 g');
  assert.match(await text('.averages'), /Nasycené tuky, cukry a sůl jsou průměr jen ze 3 celých dnů\. V ostatních je u většiny jídla neznáme\./);
  // A small thing that does not say it makes it the least there was.
  await addEntry(-3, '15:00', 'afternoon_snack', 'Káva s cukrem', [item('cukr', 5, 20, 0, 5, 0, 0, 0)]);
  await show();
  await button('Všechny hodnoty').click();
  all = await rows();
  assert.deepEqual([all['z toho nasycené'][0], all['Sůl'][0]], ['aspoň 10 g', 'aspoň 3 g']);
  assert.match(await text('.averages'), /„Aspoň“ má hodnota, kterou některé jídlo neuvádí\./);
  // A day that does not say it has a gap, not a low column.
  await picker().selectOption('Sůl');
  assert.match(await course(), /Kde sloupec chybí, tam hodnotu u většiny jídla neznáme/);
  await until(async () => assert.equal(await page.locator('.course .chart-column').count(), 4));
});

await test('too few days that say it: nobody knows, instead of a low number', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/weeks')) return null;
    const week = JSON.parse(body);
    week.all.details = { saturated_fat: null, sugars: null, salt: null, at_least: ['saturated_fat', 'sugars', 'salt'], days: { saturated_fat: 1, sugars: 1, salt: 1 } };
    return JSON.stringify(week);
  };
  await show();
  await button('Všechny hodnoty').click();
  const all = await rows();
  network.rewrite = null;
  assert.deepEqual([all['z toho nasycené'][0], all['z toho cukry'][0], all['Sůl'][0]], ['neví se', 'neví se', 'neví se']);
  assert.match(await text('.averages'), /Nasycené tuky, cukry a sůl u většiny jídla neznáme\. Nízké číslo by klamalo\./);
});

await test('without a signal the last known averages', async () => {
  await show();
  network.down = true;
  await page.evaluate(() => { location.hash = '#/'; });
  await settled();
  await page.evaluate(() => { location.hash = '#/prehled'; });
  await page.getByText('Bez signálu. Tohle je poslední známý stav.').waitFor();
  assert.equal(Object.keys(await rows()).length, 5);
  await picker().selectOption('Sacharidy');
  assert.match(await course(), /g sacharidů/);
  network.down = false;
});

await test('320 px and twice the text: nothing sticks out', async () => {
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (phone) => {
    await phone.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
    });
    await go('/prehled', phone);
    for (const length of ['Týden', 'Měsíc', 'Čtvrt roku']) {
      await button(length, {}, phone).click();
      await settled(phone);
      await button('Všechny hodnoty', {}, phone).click();
      await until(async () => assert.equal(await phone.evaluate(() => document.documentElement.scrollWidth), 320, length));
      await button('Méně hodnot', {}, phone).click();
    }
  });
});

await end();
