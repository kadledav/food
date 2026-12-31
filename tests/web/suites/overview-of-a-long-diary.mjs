// The overview of 56 days: the week, patterns, energy, where the fat came from.

import assert from 'node:assert/strict';

import { addLongDiary } from '../lib/diary.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, PASSWORD, start } from '../lib/world.mjs';

const {
  page,
  network,
  newPhone,
  test,
  end,
  api,
  addPhotoEntry,
  analysed,
  changeProfile,
  settled,
  go,
  leaveBy,
  button,
  text,
  typeCode,
  logInFirstTime,
} = await start();

const DIAGNOSIS = /příčinou|způsob|alergi|intoleranc|nemoc|diagn|žluč|nesnáš/i;

await test('empty: a quiet screen, nothing to accuse', async () => {
  await go('/overview');
  await page.getByText('Zatím nic nevyčnívá.').waitFor();
  assert.equal(await page.locator('.proposal').count(), 0);
  assert.equal(await page.locator('.week').count(), 0);
});

await addLongDiary({ api, addPhotoEntry, analysed, changeProfile });

await test('week: what went well first, one thing to try', async () => {
  await go('/overview');
  await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).waitFor();
  const w = await text('.week');
  assert.ok(w.indexOf('Povedlo se') < w.indexOf('Zkus příště') || !w.includes('Zkus'));
  assert.ok(!/super|skvěl|bravo|hurá/i.test(w));
});

await test('patterns: counted, may be a chance, no diagnosis', async () => {
  const x = await text('.overview');
  assert.match(x, /Může to být náhoda/);
  assert.match(x, /Smažený sýr/);
  assert.ok(!DIAGNOSIS.test(x));
  assert.ok(x.indexOf('Tučná jídla') > 0 && x.indexOf('Tučná jídla') < x.indexOf('Smažený sýr | před'));
});

await test('too many foods for patterns and fiber: the rest of the overview stands', async () => {
  await go('/');
  network.rule('GET', /troubles\/patterns/, 'refuse');
  network.rule('GET', /nourishment/, 'refuse');
  await go('/overview');
  await page.locator('.week').waitFor();
  await settled();
  assert.doesNotMatch(await text('.overview'), /Co se opakuje|Vláknina a|Nejde to|se nepovedlo/);
  // Nobody knows whether some package hides fiber.
  assert.match(await text('.averages'), /Vláknina\saspoň \d+ g/);
});

await test('overview: the period first, the last week after its charts, the way to the patterns', async () => {
  await go('/overview');
  await page.locator('.week').waitFor();
  await settled();
  const x = await text('.overview');
  const at = (w) => {
    const i = x.indexOf(w);
    assert.ok(i >= 0, w);
    return i;
  };
  // The clearest of the patterns is the link itself.
  const pattern = /^Smažený sýr: \d+krát z \d+ potom potíže$/;
  assert.ok(at('Smažený sýr: ') < at('Týden'));
  assert.ok(at('Posledních 7 dní') < at('Odkud byl tuk'));
  assert.ok(at('Váha |') < at('Odkud byl tuk'));
  assert.ok(at('Odkud byl tuk') < at('Ohlédnutí za minulým týdnem'));
  await button(pattern).click();
  await settled();
  const y = (await page.getByRole('heading', { name: 'Co se opakuje před potížemi' }).boundingBox()).y;
  assert.ok(y >= 0 && y < 500);
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Co se opakuje před potížemi');
});

await test('energy: what, why, both numbers; the profile changed elsewhere meanwhile', async () => {
  const e = await api('GET', '/energy');
  assert.ok(e.proposal);
  const o = await api('GET', '/profile');
  await api('PUT', '/profile', { revision: o.revision, profile: o.profile });
  await button('Použít').click();
  await until(async () => {
    assert.equal((await api('GET', '/profile')).target.kcal, e.proposal.kcal);
    assert.equal(await page.locator('.proposal').count(), 0);
  });
  await page.getByText('Teď se čeká, co udělá').waitFor();
  assert.ok((await api('GET', '/profile')).profile.adjustment_kcal < 0);
});

await test('energy: taken back in the goal', async () => {
  await go('/goal');
  await page.getByText('Energie je upravená').waitFor();
  await settled();
  await button('Zrušit úpravu').scrollIntoViewIfNeeded();
  await button('Zrušit úpravu').click();
  await until(async () => assert.equal((await api('GET', '/profile')).profile.adjustment_kcal, 0));
  await until(async () => assert.equal(await page.getByText('Energie je upravená').count(), 0));
  assert.ok(!/^\s*0\s*$/m.test(await page.locator('main').innerText()));
});

await test('without a signal: the last known, no error', async () => {
  await go('/');
  await page.locator('.left').waitFor();
  await settled();
  await go('/overview');
  await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).waitFor();
  network.down = true;
  await go('/');
  await go('/overview');
  await page.getByText('Bez signálu').first().waitFor();
  assert.equal(await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).count(), 1);
  network.down = false;
});

await test('a question mark is not on the line', async () => {
  for (const [d, f] of [
    [-1, 42],
    [-2, 45],
    [-5, 48],
  ]) {
    await api('POST', '/entries', {
      key: newKey(),
      date: day(d),
      time: '10:00',
      meal: 'morning_snack',
      title: 'x',
      items: [item('x', 300, 300, 20, 60, f - 23, f - 23)],
      flags: [],
    });
    await addPhotoEntry({ note: 'nesmysl', date: day(d), time: '16:00', meal: 'afternoon_snack' });
  }
  await sleep(1500);
  await go('/overview');
  await settled();
  const g = await page.evaluate(() => {
    const s = document.querySelector('.chart-columns svg');
    const l = +s.querySelectorAll('.chart-limit')[0].getAttribute('y1');
    return {
      l,
      q: [...s.querySelectorAll('text')]
        .filter((t) => t.textContent === '?')
        .map((t) => {
          const b = t.getBBox();
          return [t.getAttribute('class'), b.y + b.height * 0.25, b.y + b.height * 0.8].map((v) =>
            typeof v === 'number' ? Math.round(v) : v,
          );
        }),
    };
  });
  await page.locator('.chart-columns').first().scrollIntoViewIfNeeded();
  for (const [, a, z] of g.q) assert.ok(g.q.length >= 4 && (g.l < a || g.l > z));
});

// The server's answers changed on their way: what an ordinary diary does not have.
const SOURCES = [
  { title: 'Pochybný jogurt', fat: 0, fat_high: 30, count: 1 },
  { title: 'Smažený sýr', fat: 20, fat_high: 25, count: 2 },
  { title: 'Rohlík', fat: 3, fat_high: 3, count: 1 },
];
let some = SOURCES;
let off = false;

await page.route('**/api/statistics**', async (r) => {
  const x = await r.fetch();
  const j = await x.json();
  r.fulfill({ response: x, json: { ...j, fat_sources: some, ...(off && { fat_limit: null }) } });
});

await page.route('**/api/summary**', async (r) => {
  const x = await r.fetch();
  const j = await x.json();
  r.fulfill({ response: x, json: { ...j, swap: null, fat_sources: some, fat: { ...j.fat, days: 1 } } });
});

const bars = () => page.locator('section > .sources i').evaluateAll((a) => a.map((i) => i.style.width));

for (const without of [false, true])
  await test(
    'sources in the order of the server, a possible fat as a range, ' + (without ? 'without' : 'with') + ' the limit',
    async () => {
      off = without;
      await go('/x');
      await go('/overview');
      await page.locator('section > .sources').waitFor();
      await until(async () => assert.match(await text('section > .sources'), /Pochybný/));
      const x = await text('section > .sources');
      assert.match(
        x,
        /^Pochybný jogurt \| až 30 g tuku \| Smažený sýr \| až 25 g tuku, 2krát \| Rohlík \| 3 g tuku$/,
      );
      assert.deepEqual((await bars()).map(parseFloat).map(Math.round), [100, 83, 10]);
      assert.match(await text('.week'), /mohlo být v jídle „Pochybný jogurt“, možná až 30 g/);
      if (!without) {
        await page.locator('section > .sources').scrollIntoViewIfNeeded();
      }
    },
  );

await test('nothing but zeros divides by nothing', async () => {
  some = [{ title: 'Voda', fat: 0, fat_high: 0, count: 1 }];
  await go('/x');
  await go('/overview');
  await until(async () => assert.match(await text('section > .sources'), /Voda/));
  assert.deepEqual(await bars(), ['0%']);
  assert.ok(!/NaN|Infinity/.test(await text('.overview')));
});

await page.unrouteAll();

await test('a doubtful product among the sources of the fat', async () => {
  await typeCode('8590000000121');
  await page.locator('.advice').waitFor();
  const n = (await api('GET', '/days/' + day())).entries.length;
  await page.getByLabel('Jiné množství').fill('2000');
  await until(() => assert.match(network.lastUrl, /amount=2000/));
  await sleep(600);
  await leaveBy(button('Zapsat'));
  await until(async () => assert.equal((await api('GET', '/days/' + day())).entries.length, n + 1));
  const all = (await api('GET', `/statistics?from=${day(-6)}&to=${day()}`)).fat_sources;
  await go('/overview');
  await button('Víc jídel s tukem').click();
  await until(async () => assert.match(await text('section > .sources'), /Jogurt bez viny[^|]* \| až \d+ g tuku/));
  const shown = (await page.locator('section > .sources strong').allInnerTexts()).map((x) => x.replace(/\u00a0/g, ' '));
  assert.deepEqual(
    shown,
    all.map((x) => x.title),
  );
  await page.locator('section > .sources').scrollIntoViewIfNeeded();
});

await test('another person sees nothing of it', async () => {
  await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' });
  const phone = await newPhone();
  const other = await phone.newPage();
  await other.goto(network.url);
  await logInFirstTime('petr', other);
  await go('/overview', other);
  await other.getByText('Zatím nic nevyčnívá.').waitFor();
  assert.equal(await other.locator('.week').count(), 0);
  await phone.close();
});

await end();
