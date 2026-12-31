// Recipes when answers are lost and when somebody changes them meanwhile, and
// what an own meal with something unknown in it goes through.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, entries, addMeal, fresh, go, button, link, dialogButton, reads, settled, online,
} = await start({ beforeEach: 'startOver' });

const POT = { title: 'Čočka', items: [item('čočka', 400, 1320, 96, 220, 6, 8), item('olej', 30, 270, 0, 0, 30), item('mrkev', 200, 80, 2, 18, 0.4, 0.6)], flags: [], portions: 4 };
const cook = (more = {}) => api('POST', '/meals', { key: newKey(), ...POT, ...more });
const meals = () => api('GET', '/meals');
const count = (many) => until(async () => {
  const all = await entries();
  assert.equal(all.length, many);
  return all;
});
const wholeFat = ({ totals }) => Math.round(totals.fat_high);

await test('changed or deleted meanwhile: what the person saw is written', async () => {
  const meal = await cook();
  await go('/again');
  network.down = true;
  await button(/Čočka/).click();
  await reads(/Zapíše se později/);
  await api('PUT', `/meals/${meal.id}`, { revision: meal.revision, ...POT, items: [item('máslo', 100, 740, 1, 1, 82)] });
  network.down = false;
  await online();
  const [entry] = await count(1);
  assert.deepEqual([entry.portion, entry.items.length, wholeFat(entry)], [1, 3, 10]);

  await go(`/meals/${meal.id}/portion`);
  await reads(/Radši ne/);
  network.down = true;
  await button('Zapsat', { exact: true }).click();
  await reads(/Zapíše se později/);
  await api('DELETE', `/meals/${meal.id}`);
  network.down = false;
  await online();
  assert.deepEqual((await count(2)).map(wholeFat).sort((a, b) => a - b), [10, 21]);
});

await test('lost answers: eaten, read and saved only once', async () => {
  const meal = await cook();
  await go(`/meals/${meal.id}/portion`);
  await button('dvě porce').click();
  await settled();
  const eaten = network.rule('POST', /meals\/\d+\/eat/, 'lose');
  await button('Zapsat', { exact: true }).click();
  await page.locator('[data-focus^=entry-]').waitFor({ timeout: 25_000 });
  await count(1);
  assert.equal(eaten.hits, 1);

  await go('/recipes/new');
  await page.locator('#recipe-text').fill('pro 2: 300 g kuřecích prsou, 100 g rýže');
  const sent = network.rule('POST', /drafts\?/, 'lose');
  await button('Přečíst').click();
  await reads(/Sedí recept/, '#screen', 25_000);
  assert.deepEqual([sent.hits, (await api('GET', '/drafts')).length], [1, 1]);

  // All of them: Chromium itself sends some once more.
  const saved = network.rule('POST', /meals$/, 'lose', Infinity);
  await button('Uložit').click();
  await reads(/Server neodpovídá/);
  assert.ok(saved.hits > 0);
  network.clear();
  await page.getByLabel('Název jídla').fill('Jiný název');
  await button('Uložit').click();
  await page.waitForURL(/portion\/new/);
  assert.deepEqual((await meals()).map(({ title }) => title).sort(), ['Jiný název', 'Čočka']);
});

await test('what was unknown is filled in, and it was in the pot when it was weighed', async () => {
  await api('POST', '/foods', { name: 'Chilli pasta', per_100: { kcal: 200, protein: 1, carbs: 10, fat: 15, fat_high: 15, fiber: 1 }, flags: ['spicy'], codes: [] });
  const { id } = await cook({ unknown: ['chilli pasta', 'tajná směs'], cooked_grams: 1500 });
  await go(`/meals/${id}`);
  await button('Doplnit „tajná směs“').click();
  const last = page.locator('.item-edit').last();
  await last.getByLabel('Energie (kcal)').fill('20');
  await last.getByLabel('Tuky (g)').fill('0');
  await button('Doplnit „chilli pasta“').click();
  await page.locator('.offer').first().click();
  assert.equal(await page.getByLabel('Hotové jídlo váží (g)').inputValue(), '1500');
  await button('Uložit').click();
  await page.waitForURL(/portion$/);
  const [now] = await meals();
  assert.deepEqual([now.unknown, now.items.length, now.cooked_grams], [[], 5, 1500]);
});

await test('an entry that was a whole pot becomes a recipe', async () => {
  const entry = await addMeal('Polévka', 24);
  await go(`/entries/${entry.date}/${entry.id}`);
  await button('Mezi moje jídla').click();
  await page.getByLabel('Na kolik porcí to je').fill('6');
  await dialogButton('Uložit').click();
  await page.waitForURL(/portion\/new/);
  assert.deepEqual((await meals()).map(({ portions, per_portion: one }) => [portions, one.fat]), [[6, 4]]);
});

await test('suggestions leave the incomplete one out; an entry can be completed', async () => {
  const whole = await cook();
  const partly = await cook({ title: 'Něco', unknown: ['houby'] });
  const eat = (id, more) => api('POST', `/meals/${id}/eat`, { key: newKey(), portion: 1, ...more });
  for (const offset of [-1, -2]) for (const { id } of [whole, partly]) await eat(id, { date: day(offset), time: '12:00' });
  await go('/suggestions/lunch');
  await reads(/Čočka/);
  assert.equal(await link(/Něco/).count(), 0);
  await link(/Čočka/).click();
  await page.waitForURL(/portion\/suggestions$/);
  await link('Zpět').click();
  await page.waitForURL(/#\/suggestions/);

  const entry = await eat(partly.id);
  await go(`/entries/${entry.date}/${entry.id}/edit`);
  await button('Vynechat „houby“').click();
  await button('Uložit').click();
  await page.waitForURL(/entries\/[^/]+\/\d+$/);
  assert.deepEqual((await entries())[0].unknown, []);
});

await test('a copy that waits in the phone is incomplete at once too', async () => {
  const { id } = await cook({ title: 'Něco', unknown: ['houby'] });
  const entry = await api('POST', `/meals/${id}/eat`, { key: newKey(), portion: 1, date: day(-1), time: '12:00' });
  await go(`/entries/${entry.date}/${entry.id}`);
  network.down = true;
  await button('Zapsat znovu teď').click();
  await page.waitForURL(/#\/$/);
  await reads(/chybí část jednoho jídla/);
  network.down = false;
  await online();
  const [copy] = await count(1);
  assert.deepEqual(copy.unknown, ['houby']);
});

await test('nothing is wider than a small phone, also with large text', async () => {
  const { id } = await cook({ unknown: ['chilli pasta'], cooked_grams: 1500, title: 'Čočka na kyselo se zeleninou' });
  const { width, height } = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 640 });
  try {
    for (const where of [`/meals/${id}/portion`, `/meals/${id}`, '/recipes/new', '/again']) {
      await fresh();
      await go(where);
      for (const size of ['', '200%']) {
        await page.evaluate((size) => { document.documentElement.style.fontSize = size; }, size);
        await sleep(100);
        assert.equal(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth), 0, `${where} ${size}`);
      }
      await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
    }
  } finally {
    await page.setViewportSize({ width, height });
  }
});

await end();
