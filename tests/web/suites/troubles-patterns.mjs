// What repeats before troubles, and what is eaten so often that nothing can be said.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, test, end, api, addEntry, go, text } = await start();

const part = (name, fat, high) => item(name, 200, 300, 10, 30, fat, high);

for (let d = 40; d >= 11; d--) {
  await addEntry(-d, '18:00', 'dinner', 'Večeře ' + (d % 7), [part('chléb', 3, 4), part('příloha ' + (d % 7), 2, 3)]);
  if (d % 5 === 0) await api('POST', '/troubles', { key: newKey(), date: day(-d), time: '20:00' });
}

await test('always eaten: said instead of nothing stands out', async () => {
  const f = await api('GET', `/troubles/patterns?from=${day(-89)}&to=${day()}`);
  assert.equal(f.items.length + f.meals.length + f.flags.length, 0);
  assert.ok(f.always.items.some((i) => i.name === 'chléb'));
  await go('/prehled');
  await page.getByText('Co se opakuje před potížemi').waitFor();
  const x = await text('.overview');
  assert.match(x, /Chléb je skoro u každého jídla v tu část dne, takže nejde poznat, jestli na tom záleží\./);
  assert.ok(!/nic nevyčnívá/.test(x));
  await page.getByText('Co se opakuje před potížemi').scrollIntoViewIfNeeded();
});

await test('the same in the report', async () => {
  await go('/pro-lekare');
  await page.locator('.paper').waitFor();
  await page.evaluate(() => 0);
  const x = await text('.paper');
  if (!/Chléb je skoro/.test(x));
  assert.match(x, /Chléb je skoro u každého jídla/);
  assert.ok(!/nic nevyčnívá/.test(x));
});

await test('the words for all shapes of the answer', async () => {
  const say = (patterns) =>
    page.evaluate(async (pt) => {
      const { patternWords } = await import('/js/views/patterns.js');
      const d = document.createElement('div');
      d.append(...patternWords(pt).flat(9).filter(Boolean));
      return d.textContent.replace(/\u00a0/g, ' ');
    }, patterns);
  const n = (...a) => a.map((name) => ({ name, times: 9, before: 3, others: { times: 0, before: 0 } }));
  const base = { troubles: 6, minimum: 3, window_hours: 6, meals: [], items: [], flags: [], fat: null };
  assert.match(await say(base), /^Zatím nic nevyčnívá\./);
  let x = await say({ ...base, always: { fat: true, meals: [], items: [], flags: [] } });
  assert.match(x, /^Skoro každé jídlo je tu přes limit tuku, takže není s čím srovnávat\./);
  assert.ok(!/nevyčnívá/.test(x));
  x = await say({
    ...base,
    always: {
      fat: false,
      meals: n('Chléb'),
      items: n('chléb', 'máslo'),
      flags: [{ flag: 'fried', times: 9, before: 3, others: { times: 0, before: 0 } }],
    },
  });
  assert.match(x, /^Chléb, máslo a smažené jsou skoro u každého jídla/);
  x = await say({ ...base, always: { fat: false, meals: [], items: n('chléb', 'máslo', 'čaj', 'sůl', 'med'), flags: [] } });
  assert.match(x, /^Chléb, máslo, čaj a další jsou/);
  x = await say({
    ...base,
    items: [{ name: 'majonéza', times: 6, before: 4, others: { times: 34, before: 0 } }],
    always: { fat: false, meals: [], items: n('chléb'), flags: [] },
  });
  assert.match(x, /^Může to být náhoda/);
  assert.match(x, /majonéza/);
  assert.match(x, /Chléb je skoro u každého jídla/);
});

await end();
