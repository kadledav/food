// What was eaten as one meal and what only has the same name.

import assert from 'node:assert/strict';

import { day, now, until } from '../lib/time.mjs';
import { BISCUITS, item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, addMeal, wipe, settled, go, startOver, button, text, openProduct } =
  await start();

const part = (name, fat, high) => item(name, 200, 300, 10, 30, fat, high);
const heading = (meal) => page.locator('.meals h2', { hasText: meal });
const head = async (meal) => (await heading(meal).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const red = (meal) => heading(meal).locator('small.over').count();
const AGO = -2;
const thatDay = `/day/${day(AGO)}`;

await test('two snacks with a pause: the sum is not said to be over the limit of a meal', async () => {
  const a = await addEntry(AGO, '00:20', 'late_snack', 'Sýr', [part('sýr', 8, 9)]);
  const b = await addEntry(AGO, '23:50', 'late_snack', 'Oříšky', [part('oříšky', 8, 9)]);
  const srv = (await api('GET', '/days/' + day(AGO))).meals.find((m) => m.meal === 'late_snack');
  assert.equal(srv.fat_high, 18);
  assert.equal(srv.verdict.portion, null);
  await go(thatDay);
  assert.match(await head('Pozdní svačina'), /18 g tuku$/);
  assert.equal(await red('Pozdní svačina'), 0);
  await page.locator('a.meal', { hasText: 'Oříšky' }).click();
  await page.locator('.verdict').first().waitFor();
  const x = await text('#screen');
  assert.ok(!/K pozdní svačině už bylo/.test(x), x.slice(0, 300));
  assert.ok(!/přes limit/.test(x));
  for (const e of [a, b]) await api('DELETE', '/entries/' + e.id);
});

await test('one meal over the limit: said as before; the worse of two is told', async () => {
  await addEntry(AGO, '12:00', 'lunch', 'Polévka', [part('polévka', 7, 8)]);
  await addEntry(AGO, '12:30', 'lunch', 'Řízek', [part('řízek', 9, 11)]);
  await addEntry(AGO, '18:00', 'dinner', 'Losos', [part('losos', 10, 12)]);
  await go(thatDay);
  assert.match(await head('Oběd'), /19 z 15 g tuku$/);
  assert.equal(await red('Oběd'), 1);
  assert.match(await head('Večeře'), /12 z 15 g tuku$/);
  assert.equal(await red('Večeře'), 0);
  await addEntry(AGO, '00:20', 'late_snack', 'Klobása', [part('klobása', 20, 22)]);
  await addEntry(AGO, '23:50', 'late_snack', 'Oříšky', [part('oříšky', 3, 4)]);
  await go(thatDay);
  assert.match(await head('Pozdní svačina'), /26 z 15 g tuku$/);
  assert.equal(await red('Pozdní svačina'), 1);
});

await test('before the server says it, only the grams are shown', async () => {
  await go(thatDay);
  const r = await page.evaluate(async (d) => {
    const k = await import('/js/reckoning.js');
    const y = {
      totals: { fat_high: 9 },
      meals: [{ meal: 'late_snack', fat_high: 9, missing: 0, verdict: { level: 'ok', portion: null } }],
      entries: [],
      diet: null,
      energy: null,
      missing: 0,
    };
    const e = { id: 9, time: '23:50', meal: 'late_snack', items: [{}], totals: { fat_high: 9 } };
    return [k.withEntry(y, e).meals[0], k.withEntry({ ...y, meals: [] }, e).meals[0]];
  }, 0);
  assert.equal(r[0].fat_high, 18);
  assert.equal(r[0].verdict, null);
  assert.equal(r[1].verdict, null);
  // a waiting snack does not judge the one of the night
  await addEntry(0, '00:01', 'late_snack', 'Sýr', [part('sýr', 8, 9)]);
  await addEntry(-1, '00:01', 'late_snack', 'Oříšky', [part('oříšky', 8, 9)]);
  await go('/');
  network.down = true;
  await button('Jinak').click();
  await page
    .getByRole('dialog')
    .getByRole('button', { name: /Oříšky/ })
    .first()
    .click();
  await page.getByText('Zapíše se později').waitFor();
  assert.match(await head('Pozdní svačina'), /9 z 15 g tuku$/);
  assert.equal(await red('Pozdní svačina'), 0);
  network.down = false;
  await until(async () => assert.equal((await api('GET', '/days/' + day())).entries.length, 2), 40000);
  await settled();
  const m = (await api('GET', '/days/' + day())).meals;
  for (const one of m) {
    assert.equal(
      (await red(one.meal === 'late_snack' ? 'Pozdní svačina' : 'g tuku')) > 0,
      m.some((x) => (one.meal !== 'late_snack' || x === one) && x.verdict.portion !== null),
    );
  }
});

await startOver();

await test('one measure for what was eaten and for the sum', async () => {
  await wipe();
  const it = { ...item('polévka', 300, 400, 20, 20, 12), fat_high: 14 };
  await api('POST', '/entries', { key: newKey(), date: day(), time: now(), title: 'Polévka', flags: [], items: [it] });
  await openProduct(BISCUITS);
  const x = await text('.product');
  // The verdict has the sum, under it is what is left.
  assert.match(x, /až 20 g tuku, limit na jídlo je 15 g/);
  assert.match(x, /zbývá 1 g\./);
  await wipe();
  await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: now(),
    title: 'Polévka',
    flags: [],
    items: [item('polévka', 300, 400, 20, 20, 12)],
  });
  await openProduct(BISCUITS);
  assert.match(await text('.product'), /18 g tuku, limit na jídlo je 15 g/);
  await wipe();
});

await test('nothing left of the limit of the meal is said, whatever is left of the day', async () => {
  await api('POST', '/entries', { key: newKey(), date: day(), time: now(), title: 'Sýr', flags: [], items: [item('sýr', 100, 350, 25, 1, 20)] });
  await go('/');
  await until(async () => assert.match(await text('.left'), /na \S+( \S+)? už nic/));
  await wipe();
});

await startOver();

await test('overview: averages without today', async () => {
  for (let d = 3; d <= 9; d++) await addMeal('Oběd', 20, 'lunch', { date: day(-d) });
  await addMeal('Snídaně', 1);
  await page.goto(network.url + '/#/overview');
  await button('Měsíc').click();
  await settled();
  const s = await api('GET', `/statistics?from=${day(-29)}&to=${day(-1)}`);
  const x = await text('.overview');
  // Of the days with only a lunch nobody knows the rest.
  assert.equal(s.all.average, null);
  assert.match(x, /Zapsaný celý není žádný den ze 29, průměr by nic neřekl\..*Dnešek se počítá, až skončí\./);
  assert.doesNotMatch(x, /Průměr stojí|Všechny hodnoty|Do limitu se vešel/);
});

await end();
