// A usual meal again, own meals, leftovers and other days.

import assert from 'node:assert/strict';

import { addUsualMeals } from '../lib/diary.mjs';
import { day, sleep } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  addEntry,
  addMeal,
  addPhotoEntry,
  settled,
  go,
  goAnew,
  fresh,
  startOver,
  button,
  link,
  dialogButton,
  text, reads,
} = await start({ serviceWorkers: 'allow' });

await addUsualMeals({ api, addPhotoEntry });
await fresh();
const today = () => api('GET', `/days/${day()}`);

await test('two taps from the day write a usual meal, with undo', async () => {
  const n = (await today()).entries.length;
  await button('Jinak').click();
  await settled();
  await page.locator('dialog .again').first().click();
  await page.locator('.just-written .written').waitFor();
  await settled();
  assert.equal((await today()).entries.length, n + 1);
  assert.doesNotMatch(await text('.just-written'), /porce/, 'nothing to say about a whole one');
  await button('Změnit porci').click();
  await settled();
  await button('půlka porce').click();
  await settled();
  const e = (await today()).entries.find((x) => x.portion === 0.5);
  assert.ok(e);
  await page.locator('.just-written', { hasText: 'půlka porce' }).waitFor();
  await button('Vrátit').click();
  await settled();
  assert.equal((await today()).entries.length, n);
  assert.equal(await page.locator('.just-written .written').count(), 0);
});

await test('Znovu: search without accents', async () => {
  await go('/znovu/' + day());
  await settled();
  await page.locator('#again-search').fill('kureci');
  await settled();
  assert.equal(await page.locator('.again-list').first().locator('li').count(), 1);
  await page.locator('#again-search').fill('xyz');
  // It looks only among some of the diary, so it does not say that the meal was never there.
  await reads(/Nic takového tu není\. Z deníku se hledá jen ve 30 nejčastějších jídlech .* nebo ho zapiš ručně/);
});

await test('entry: keep as own, rename, delete', async () => {
  const d = await today();
  const e = d.entries.find((x) => x.title.startsWith('Ovesná'));
  await go(`/zaznam/${day()}/${e.id}`);
  await button('Mezi moje jídla').click();
  await settled();
  await page.locator('#own-title').fill('Ranní kaše');
  await dialogButton('Uložit').click();
  await settled();
  assert.equal((await api('GET', '/meals'))[0].title, 'Ranní kaše');
  await go('/znovu');
  await settled();
  await link('Upravit moje jídlo Ranní kaše').click();
  await settled();
  await page.locator('#meal-title').fill('Kaše do ruky');
  await button('Uložit').click();
  await sleep(500);
  assert.equal((await api('GET', '/meals'))[0].title, 'Kaše do ruky');
  assert.match(page.url(), /znovu$/);
  await link('Upravit moje jídlo Kaše do ruky').click();
  await settled();
  await button('Smazat z mých jídel').click();
  await button('Smazat', { exact: true }).click();
  await settled();
  assert.equal((await api('GET', '/meals')).length, 0);
});

await test('entry: leftovers for tomorrow, more days, undo', async () => {
  const e = (await today()).entries.find((x) => x.title.startsWith('Zeleninová'));
  await go(`/zaznam/${day()}/${e.id}`);
  await settled();
  await button('Zbylo na zítra').click();
  await settled();
  await dialogButton('půlka porce').click();
  await page.getByText('Zapsáno na zítřek').waitFor();
  await settled();
  let z = await api('GET', '/days/' + day(1));
  assert.equal(z.entries.length, 1);
  assert.equal(z.entries[0].portion, 0.5);
  await page.getByText('Příště bez focení').scrollIntoViewIfNeeded();
  await link('Ukázat').click();
  await settled();
  await page.getByRole('heading', { name: /Zítra/ }).waitFor();
  await go('/');
  await settled();
  await page.locator('.strip').getByRole('link', { name: /Zítra/ }).waitFor();
  await go(`/zaznam/${day()}/${e.id}`);
  await settled();
  await button('Na jiné dny').click();
  await settled();
  const days = page.locator('.calendar button:not([disabled])');
  const k = await days.count();
  await days.nth(k - 3).click();
  await days.nth(k - 5).click();
  await dialogButton('Zapsat').click();
  await page.getByText(/Zapsáno na 3/).waitFor();
  await button('Vrátit').click();
  await page.getByText('Vráceno.').waitFor();
});

await test('write again today from an old day', async () => {
  const old = (await api('GET', '/days/' + day(-3))).entries[1];
  const n = (await today()).entries.length;
  await go(`/zaznam/${day(-3)}/${old.id}`);
  await settled();
  await button('Zapsat znovu teď').click();
  await settled();
  assert.match(page.url(), /#\/$/);
  await page.locator('.just-written .written').waitFor();
  assert.equal((await today()).entries.length, n + 1);
  await button('Vrátit').click();
  await settled();
});

await test('offline: written later, once, portion before sending', async () => {
  await go('/');
  await settled();
  const n = (await today()).entries.length;
  await context.setOffline(true);
  await button('Jinak').click();
  await page.locator('dialog .again').first().click();
  await settled();
  await page.getByText('Zapíše se později').waitFor();
  await page.locator('.just-written').getByRole('button', { name: 'Změnit porci', exact: true }).click();
  await button('dvě porce').click();
  await settled();
  await context.setOffline(false);
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await sleep(1500);
  const d = await today();
  assert.equal(d.entries.length, n + 1);
  assert.ok(
    d.entries.some((x) => x.portion === 2),
    JSON.stringify(d.entries.at(-1)) + (await page.locator('.just-written').innerText()),
  );
});

await startOver();

await test('Znovu says the portion without asking for the entries', async () => {
  const m = await addEntry(-1, '12:00', 'lunch', 'Rizoto', [item('rizoto', 300, 500, 20, 60, 10, 12)]);
  await addEntry(-1, '18:00', 'dinner', 'Polévka', [item('polévka', 300, 200, 8, 20, 5, 6)]);
  const { revision, date, time, meal, title, flags, items } = m;
  await api('PUT', '/entries/' + m.id, {
    revision,
    date,
    time,
    meal,
    title,
    flags,
    portion: 0.5,
    items: items.map((i) => ({ ...i, grams: 150, kcal: 250, protein: 10, carbs: 30, fat: 5, fat_high: 6 })),
  });
  network.seen = [];
  await goAnew('/znovu/' + day());
  await button(/Rizoto/).waitFor();
  await settled();
  const x = await text('.again-list');
  assert.match(x, /Rizoto \| půlka porce, 6 g tuku, 250 kcal/);
  assert.match(x, /Polévka \| 6 g tuku/);
  assert.equal(network.seen.filter((s) => /entries\/\d+$/.test(JSON.stringify(s))).length, 0);
  await go('/co-si-dat');
  await settled();
  assert.ok(!/NaN|undefined/.test(await text('.plain-page')));
});

await startOver();

await test('again: a double portion says so', async () => {
  await addMeal('Pizza party', 9, 'lunch', { date: day(-1), time: '19:00', portion: 2 });
  await fresh();
  await settled();
  await button('Jinak').click();
  const x = await text('dialog');
  assert.match(x, /Pizza party \| dvě porce, /);
  await page.keyboard.press('Escape');
});

await end();
