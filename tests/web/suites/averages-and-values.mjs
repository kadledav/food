// "Přehled": what a usual day had, all values with their goals, which of them
// the chart shows, and what the energy came from. What nobody knows is never
// a low number.

import assert from 'node:assert/strict';

import { until } from '../lib/time.mjs';
import { engine, item, start } from '../lib/world.mjs';

const { page, network, test, end, addEntry, changeProfile, go, button, text, settled, onAnotherPhone } = await start();

const plain = (words) => words.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' ').trim();
/** {name of the row: [the average, the goal]} */
const rows = async () => Object.fromEntries((await page.locator('.averages table tbody tr').evaluateAll((all) => all.map((row) => [...row.cells].map((cell) => cell.innerText))))
  .map(([name, ...cells]) => [plain(name), cells.map(plain)]));
const picker = () => page.getByLabel('Hodnota v grafu');
const course = () => text('.course');
const show = async (length = 'Týden') => {
  await go('/x');
  await go('/overview');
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
  assert.match(words, /^Z čeho byla energie \| tuk 23 až 28 %,[ |]*sacharidy 50 %,[ |]*bílkoviny 17 %,[ |]*ostatní 10 %/);
  assert.match(words, /EFSA 45 až 60 % ze sacharidů a 20 až 35 % z tuku\. Při dietě platí limit od lékaře\. Ostatní je vláknina, alkohol a nepřesnost odhadu\.$/);
  // Above the weight, in the card of the averages.
  assert.equal(await page.locator('.averages .energy-from').count(), 1);
  assert.equal(await page.locator('.energy-from').locator('.error, .chart-over').count(), 0);
});

/** Shares of the balance as the server would say them. */
const sharesOf = async (fat, fat_high) => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/weeks')) return null;
    const week = JSON.parse(body);
    week.all.energy_from = { fat, fat_high, carbs: 60, protein: 20, rest: 20 - fat };
    return JSON.stringify(week);
  };
  await show();
  network.rewrite = null;
  return text('.energy-from');
};

await test('little fat is no mistake only when it was little by the upper estimate too', async () => {
  const doubtful = await sharesOf(11, 36);
  assert.match(doubtful, /tuk 11 až 36 %/);
  assert.match(doubtful, /limit od lékaře\./);
  assert.doesNotMatch(doubtful, /chyba/);
  assert.doesNotMatch(await sharesOf(11, 20), /chyba/);
  const sure = await sharesOf(11, 19);
  assert.match(sure, /tuk 11 až 19 %/);
  assert.match(sure, /limit od lékaře a méně než 20 % z tuku není chyba\./);
  assert.match(await sharesOf(11, 11), /tuk 11 %,/);
});

await test('the chart shows the chosen value, one chart for all', async () => {
  assert.equal(await picker().inputValue(), 'fat');
  assert.match(await course(), /limit 50 g/);
  // The likely one stands over it, so the upper estimate is called so.
  assert.match(await course(), /Dnes až 50 z 50 g tuku, 1 600 kcal/);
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
  await picker().selectOption('Tuk');
  assert.match(await course(), /průměr až 50 g tuku na den a 1 600 kcal/);
});

await test('choosing by the keyboard keeps the focus', async () => {
  await show();
  await picker().focus();
  const focused = () => page.evaluate(() => document.activeElement.getAttribute('aria-label')?.replace(/\u00a0/g, ' '));
  // An arrow opens the menu of WebKit on a Mac, which no test can see; a letter chooses without it.
  await page.keyboard.press(engine === 'webkit' ? 's' : 'ArrowDown');
  await until(async () => assert.notEqual(await picker().inputValue(), 'fat'));
  assert.equal(await focused(), 'Hodnota v grafu');
  await picker().selectOption('Cukry');
  assert.equal(await focused(), 'Hodnota v grafu');
  assert.match(await course(), /g cukrů/);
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
  // One of them says it only of a half of its food.
  await wholeDay(4, saying(), half());
  await wholeDay(6, half());
  await show();
  await button('Všechny hodnoty').click();
  let all = await rows();
  assert.equal(all['Sůl'][0], '3 g');
  assert.match(await text('.averages'), /Nasycené tuky, cukry a sůl jsou průměr jen ze 3 celých dnů\. V ostatních chybí u velké části jídla\./);
  // A small thing that does not say it makes it the least there was.
  await addEntry(-3, '15:00', 'afternoon_snack', 'Káva s cukrem', [item('cukr', 5, 20, 0, 5, 0, 0, 0)]);
  await show();
  await button('Všechny hodnoty').click();
  all = await rows();
  assert.deepEqual([all['z toho nasycené'][0], all['Sůl'][0]], ['aspoň 10 g', 'aspoň 3 g']);
  assert.match(await text('.averages'), /„Aspoň“ má hodnota, kterou některé jídlo neuvádí\./);
  // A day that does not say it has a gap, not a low column.
  await picker().selectOption('Sůl');
  assert.match(await course(), /Kde sloupec chybí, tam hodnotu u velké části jídla neznáme/);
  await until(async () => assert.equal(await page.locator('.course .chart-column').count(), 4));
});

await test('too few days that say it: nobody knows, instead of a low number', async () => {
  let days;
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/weeks')) return null;
    const week = JSON.parse(body);
    week.all.details = { saturated_fat: null, sugars: null, salt: null, at_least: ['saturated_fat', 'sugars', 'salt'], days };
    return JSON.stringify(week);
  };
  days = { saturated_fat: 0, sugars: 0, salt: 2 };
  await show();
  await button('Všechny hodnoty').click();
  const all = await rows();
  network.rewrite = null;
  assert.deepEqual([all['z toho nasycené'][0], all['z toho cukry'][0], all['Sůl'][0]], ['neví se', 'neví se', 'neví se']);
  // Each with its own reason, and nothing is "aspoň" when it is not said at all.
  assert.match(await text('.averages'), /Nasycené tuky a cukry u velké části jídla neznáme, nízké číslo by klamalo\. Sůl známe jen u 2 celých dnů, průměr by nic neřekl\./);
  assert.doesNotMatch(await text('.averages'), /Aspoň/);
});

await test('without a signal the last known averages', async () => {
  await show();
  network.down = true;
  await page.evaluate(() => { location.hash = '#/'; });
  await settled();
  await page.evaluate(() => { location.hash = '#/overview'; });
  await page.getByText('Bez signálu. Tohle je poslední známý stav.').waitFor();
  assert.equal(Object.keys(await rows()).length, 5);
  await picker().selectOption('Sacharidy');
  assert.match(await course(), /g sacharidů/);
  network.down = false;
});

await test('a week of the quarter with the salt of two days says so', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/quarters')) return null;
    const quarter = JSON.parse(body);
    quarter.weeks[12].details = { saturated_fat: null, sugars: null, salt: null, days: { saturated_fat: 0, sugars: 1, salt: 2 } };
    return JSON.stringify(quarter);
  };
  await show('Čtvrt roku');
  network.rewrite = null;
  for (const [name, words] of [
    ['Sůl', /sůl známe jen u 2 celých dnů, průměr/], ['Cukry', /cukry známe jen u 1 celého dne, průměr/], ['Nasycené tuky', /nasycené tuky u velké části jídla neznáme, průměr/],
  ]) {
    await picker().selectOption(name);
    assert.match(await course(), words);
  }
});

await test('an average of a detail in the quarter says that it is of fewer days', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/quarters')) return null;
    const quarter = JSON.parse(body);
    quarter.weeks[12].details = { saturated_fat: 10, sugars: 20, salt: 2, days: { saturated_fat: 5, sugars: 5, salt: 4 } };
    return JSON.stringify(quarter);
  };
  await show('Čtvrt roku');
  network.rewrite = null;
  await picker().selectOption('Sůl');
  assert.match(await course(), /průměr 2 g soli na den \(jen ze 4 celých dnů\) a 1 604 kcal, 5 celých dní ze 6/);
  await picker().selectOption('Cukry');
  assert.match(await course(), /průměr 20 g cukrů na den a 1 604 kcal, 5 celých dní ze 6/);
});

/** What the phone has kept, changed as an older version of the app would have kept it, and then shown without a signal. */
const keptByOlder = async (change) => {
  for (const length of ['Měsíc', 'Čtvrt roku', 'Týden']) await show(length);
  network.down = true;
  const [place, kept] = await page.evaluate(() => Object.entries(localStorage).find(([name]) => name.endsWith('.overview')));
  const answers = JSON.parse(kept);
  Object.values(answers).filter((one) => one?.statistics || one?.quarter).forEach(change);
  await page.evaluate(([name, value]) => {
    localStorage.setItem(name, value);
    location.hash = '#/';
  }, [place, JSON.stringify(answers)]);
  await settled();
  await page.evaluate(() => { location.hash = '#/overview'; });
};

await test('after an update without a signal: what the older answer has, without what it does not', async () => {
  await keptByOlder((one) => {
    const { statistics, quarter, week } = one;
    for (const all of quarter ? [quarter.all, ...quarter.weeks] : [statistics.all]) { delete all.details; delete all.energy_from; }
    for (const day of statistics?.days ?? []) delete day.untold;
    if (week) delete week.all;
  });
  await page.getByText('Bez signálu. Tohle je poslední známý stav.').waitFor();
  for (const [length, stands] of [['Týden', /Průměr stojí na 5 celých dnech ze 6\./], ['Měsíc', /Průměr stojí na 5 celých dnech ze 29\./], ['Čtvrt roku', /Průměr stojí na 5 celých dnech z 90\./]]) {
    await button(length).click();
    await settled();
    assert.match(await text('.averages'), stands, length);
    assert.deepEqual(Object.keys(await rows()), ['Energie', 'Tuky', 'Sacharidy', 'Vláknina', 'Bílkoviny'], length);
    // The older answer says no shares, and nothing of how the details stand.
    assert.equal(await page.locator('.energy-from').count(), 0, length);
    assert.equal(await button('Všechny hodnoty').count(), 0, length);
    assert.deepEqual(await picker().locator('option:disabled').allTextContents(), ['Nasycené tuky', 'Cukry', 'Sůl'], length);
    assert.match(await course(), /až 50( z 50)? g tuku/, length);
    assert.doesNotMatch(await text('.overview'), /telefon nezná|undefined|NaN/, length);
  }
  await picker().selectOption('Sacharidy');
  assert.match(await course(), /g sacharidů/);
  network.down = false;
});

await test('one so old that it did not tell whole days apart is as if it was not there', async () => {
  await keptByOlder(({ quarter, statistics }) => {
    if (quarter) delete quarter.all.total;
    else { delete statistics.all; statistics.average = { fat_high: 1, kcal: 1 }; }
  });
  for (const length of ['Týden', 'Měsíc', 'Čtvrt roku']) {
    await button(length).click();
    await page.getByText('Bez signálu. Tohle období telefon nezná, zkus to později.').waitFor();
    assert.equal(await page.locator('.averages, .course').count(), 0, length);
  }
  network.down = false;
});

await test('320 px and twice the text: nothing sticks out', async () => {
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (phone) => {
    await phone.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
    });
    await go('/overview', phone);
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
