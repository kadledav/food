// A menu asked about when nothing is left of the limit: the lightest dish first.

import assert from 'node:assert/strict';
import { day, now, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver' });
const { page, test, end, addMeal, text, ask, eat, network, entries, button, reads, backToDay } = w;

await test('nothing left of the day: the lightest dish first', async () => {
  await addMeal('Smažený sýr', 75, 'breakfast');
  await w.fresh();
  await ask('listek');
  const s = await text();
  assert.match(s, /Dnešní limit je vyčerpaný\. Když už něco, tak to nejlehčí\./);
  assert.match(s, /Nejlehčí z nabídky \| .* \| až \d+ g tuku, [\d ]+ kcal/);
  assert.doesNotMatch(s, /Radši ne|nevejde|už máš/);
  const grams = await page.locator('.dish-side strong').allInnerTexts();
  const numbers = grams.map((one) => Number(/\d+/.exec(one)[0]));
  assert.deepEqual(numbers, [...numbers].sort((a, b) => a - b));
  for (const row of await page.locator('.dish-row').all()) {
    const line = (await row.innerText()).replace(/\s+/g, ' ');
    const high = Number(/(\d+) g/.exec(line)[1]);
    assert.equal(/Moc tuku/.test(line), high > 15, line);
  }
  assert.equal(await page.locator('.answer .primary:visible').count(), 1);
  // Eating it: the shape of the page stays.
  const seen = [];
  await page.exposeFunction('note', (x) => seen.push(x));
  await page.evaluate(() => { new MutationObserver(() => window.note(Boolean(document.querySelector('.lightest')))).observe(document.querySelector('.answer-body'), { childList: true, subtree: true }); });
  await eat('celá porce');
  await reads(/Zapsáno dnes/);
  await w.settled();
  assert.ok(seen.length > 0 && seen.every(Boolean), String(seen));
  assert.equal((await entries()).length, 2);
  await button('Vrátit').click();
  await button('Dám si tohle').first().waitFor();
  await until(async () => assert.equal((await entries()).length, 1));
  await w.settled();
  await page.locator('.dish-row').nth(1).click();
  assert.doesNotMatch(await text('.dish-detail:not([hidden])'), /nevejde|S tím, co/);
  await backToDay();
});

await test('nothing left of the meal only', async () => {
  await ask('abc');
  const { diet } = (await w.questions())[0];
  await addMeal('Oběd', 20, diet.meal_so_far.meal, { time: now() });
  await w.fresh();
  await ask('listek');
  assert.match(await text(), /Limit na oběd je vyčerpaný\. Když už něco, tak to nejlehčí\./);
});

await test('something left: as before; the day row', async () => {
  await addMeal('Oběd', 48.5, 'breakfast');
  await w.fresh();
  await ask('listek');
  const s = await text();
  assert.match(s, /Od nejvhodnějšího/);
  assert.doesNotMatch(s, /vyčerpaný/);
  await w.startOver();
  await addMeal('Oběd', 60, 'breakfast');
  await w.fresh();
  await ask('listek', { isAwaited: false });
  await backToDay();
  await reads(/Nejlehčí .* \| až \d+ g tuku/);
});

await test('nothing light', async () => {
  await addMeal('Oběd', 60, 'breakfast');
  network.rewrite = (url, body) => {
    if (!/\/api\/queries/.test(url)) return null;
    const change = (q) => {
      if (!q.dishes) return q;
      const dishes = q.dishes.filter((d) => d.verdict?.too_fat);
      return { ...q, dishes, nothing_left: q.nothing_left && { ...q.nothing_left, lightest: null } };
    };
    const data = JSON.parse(body);
    return JSON.stringify(Array.isArray(data) ? data.map(change) : change(data));
  };
  await w.fresh();
  await ask('listek');
  const s = await text();
  assert.match(s, /Dnešní limit je vyčerpaný\. \| Nic lehkého tu není/);
  assert.equal(await page.locator('.answer .primary').count(), 0);
  network.rewrite = null;
});

await end();
