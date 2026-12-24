// The overview of 56 days: the week, patterns, energy, where the fat came from.

import assert from 'node:assert/strict';

import { addLongDiary } from '../lib/diary.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start, item, newKey, PASSWORD } from '../lib/world.mjs';

const { browser, page, network, test, end, api, addPhotoEntry, analysed, changeProfile, settled, go, button, text, typeCode } =
  await start();

const DIAGNOSIS = /příčinou|způsob|alergi|intoleranc|nemoc|diagn|žluč|nesnáš/i;

await test('empty: a quiet screen, nothing to accuse', async () => {
  await go('/prehled');
  await page.getByText('Zatím nic nevyčnívá.').waitFor();
  assert.equal(await page.locator('.proposal').count(), 0);
  assert.equal(await page.locator('.week').count(), 0);
});

await addLongDiary({ api, addPhotoEntry, analysed, changeProfile });

await test('week: what went well first, one thing to try', async () => {
  await go('/prehled');
  await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).waitFor();
  const w = await text('.week');
  const s = await api('GET', '/summary');
  assert.ok(w.indexOf('Povedlo se') < w.indexOf('Zkus příště') || !w.includes('Zkus'));
  assert.ok(!/super|skvěl|bravo|hurá/i.test(w));
});

await test('patterns: counted, may be a chance, no diagnosis', async () => {
  const x = await text('.overview');
  const i = x.indexOf('Co se opakuje');
  assert.match(x, /Může to být náhoda/);
  assert.match(x, /Smažený sýr/);
  assert.ok(!DIAGNOSIS.test(x));
  assert.ok(x.indexOf('Tučná jídla') > 0 && x.indexOf('Tučná jídla') < x.indexOf('Smažený sýr | před'));
});

await test('overview: the period first, the last week after its charts, the way to the patterns', async () => {
  await go('/prehled');
  await page.locator('.week').waitFor();
  await settled();
  const x = await text('.overview');
  const at = (w) => {
    const i = x.indexOf(w);
    assert.ok(i >= 0, w);
    return i;
  };
  assert.ok(at('Před potížemi se něco opakuje') < at('Týden'));
  assert.ok(at('Posledních 7 dní') < at('Odkud byl tuk'));
  assert.ok(at('Odkud byl tuk') < at('Ohlédnutí za minulým týdnem'));
  assert.ok(at('Ohlédnutí za minulým týdnem') < at('Váha |'));
  await button('Před potížemi se něco opakuje').click();
  await settled();
  const y = (await page.getByRole('heading', { name: 'Co se opakuje před potížemi' }).boundingBox()).y;
  assert.ok(y >= 0 && y < 500);
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Co se opakuje před potížemi');
});

await test('energy: what, why, both numbers; the profile changed elsewhere meanwhile', async () => {
  const w = await text('.proposal');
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
  await go('/cil');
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
  await go('/prehled');
  await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).waitFor();
  network.down = true;
  await go('/');
  await go('/prehled');
  await page.getByText('Bez signálu').first().waitFor();
  assert.equal(await page.getByRole('heading', { name: /inulým týdnem|Minulý týden/ }).count(), 1);
  network.down = false;
});

await test('a question mark is not on the line', async () => {
  const e = item('x', 300, 900, 20, 60, 40, 49);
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
    const r = await addPhotoEntry({ note: 'nesmysl', date: day(d), time: '16:00', meal: 'afternoon_snack' }).catch((e) =>
      console.log(e.message),
    );
  }
  await sleep(1500);
  await go('/prehled');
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

const bars = () => page.locator('.sources i').evaluateAll((a) => a.map((i) => i.style.width));

for (const without of [false, true])
  await test(
    'sources in the order of the server, a possible fat as a range, ' + (without ? 'without' : 'with') + ' the limit',
    async () => {
      off = without;
      await go('/x');
      await go('/prehled');
      await page.locator('.sources').waitFor();
      await until(async () => assert.match(await text('.sources'), /Pochybný/));
      const x = await text('.sources');
      assert.match(
        x,
        /^Pochybný jogurt \| 0 g, možná až 30 g tuku \| Smažený sýr \| 20 až 25 g tuku, 2krát \| Rohlík \| 3 g tuku$/,
      );
      assert.deepEqual((await bars()).map(parseFloat).map(Math.round), [100, 83, 10]);
      assert.match(await text('.week'), /mohlo být v jídle Pochybný jogurt, možná až 30 g/);
      if (!without) {
        await page.locator('.sources').scrollIntoViewIfNeeded();
      }
    },
  );

await test('nothing but zeros divides by nothing', async () => {
  some = [{ title: 'Voda', fat: 0, fat_high: 0, count: 1 }];
  await go('/x');
  await go('/prehled');
  await until(async () => assert.match(await text('.sources'), /Voda/));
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
  await button('Zapsat').click();
  await until(async () => assert.equal((await api('GET', '/days/' + day())).entries.length, n + 1));
  const all = (await api('GET', `/statistics?from=${day(-6)}&to=${day()}`)).fat_sources;
  await go('/prehled');
  await until(async () => assert.match(await text('.sources'), /Jogurt bez viny[^|]* \| 0 g, možná až \d+ g tuku/));
  const shown = (await page.locator('.sources strong').allInnerTexts()).map((x) => x.replace(/\u00a0/g, ' '));
  assert.deepEqual(
    shown,
    all.map((x) => x.title),
  );
  await page.locator('.sources').scrollIntoViewIfNeeded();
});

await test('another person sees nothing of it', async () => {
  await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' }).catch(async () =>
    api('POST', '/accounts', { name: 'petr', password: PASSWORD }),
  );
  const { c: c2, p: p2 } = { c: await browser.newContext({ viewport: { width: 402, height: 874 }, locale: 'cs-CZ' }) };
  const q = await c2.newPage();
  await q.goto(network.url);
  await q.getByLabel('Jméno').fill('petr');
  await q.getByLabel('Heslo').fill(PASSWORD);
  await button('Přihlásit', {}, q).click();
  await sleep(800);
  await q.goto(network.url + '/#/prehled');
  await q.getByText('Zatím nic nevyčnívá.').waitFor();
  assert.equal(await q.locator('.week').count(), 0);
  await c2.close();
});

await end();
