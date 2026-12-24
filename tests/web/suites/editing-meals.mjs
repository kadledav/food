// Items and values of a meal, own foods, a meal written by hand.

import assert from 'node:assert/strict';

import { addUsualMeals } from '../lib/diary.mjs';
import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, entries, addPhotoEntry, settled, go, fresh, startOver, button, link, text } = await start({
  serviceWorkers: 'allow',
});

await addUsualMeals({ api, addPhotoEntry });
await fresh();
const today = () => api('GET', `/days/${day()}`);

await test('items: grams bring the values along, add, remove, values by hand', async () => {
  const e = (await today()).entries.find((x) => x.title.startsWith('Kuřecí'));
  const id = e?.id ?? (await today()).entries[0].id;
  await go(`/zaznam/${day()}/${id}`);
  await settled();
  await link('Upravit').click();
  await settled();
  const row = page.locator('.item-edit').first();
  await row.locator('.item-grams input').fill('560');
  await settled();
  assert.match(await row.locator('.item-said').innerText(), /620\s*kcal/);
  await row.getByRole('button', { name: 'Hodnoty' }).click();
  await row.getByLabel('Tuky (g)').fill('7,5');
  await settled();
  assert.match(await row.locator('.item-said').innerText(), /8\s*g tuku/);
  await button('Přidat položku').click();
  await settled();
  await page.locator('#add-search').fill('ban');
  await page.locator('.offer').first().click();
  await settled();
  await button('Uložit').click();
  await settled();
  assert.match(page.url(), new RegExp(`/${id}$`));
  const f = (await today()).entries.find((x) => x.id === id);
  assert.equal(f.items[0].grams, 560);
  assert.equal(f.items[0].kcal, 620);
  assert.equal(f.items[0].fat, 7.5);
  assert.equal(f.items[0].fat_high, 7.5);
  assert.equal(f.items.at(-1).name, 'banán');
});

await test('new entry by hand, unfinished values are pointed at', async () => {
  await go('/novy/' + day());
  await settled();
  await page.locator('#add-search').fill('Tvaroh');
  await button('Nová položka').click();
  await settled();
  await button('Uložit').click();
  await settled();
  assert.match(await page.locator('.error').innerText(), /energii/);
  await page.getByLabel('Energie (kcal)').fill('90');
  await page.getByLabel('Tuky (g)').fill('0,5');
  await page.getByLabel('Gramy').fill('250');
  await button('Uložit').click();
  await sleep(700);
  const f = (await today()).entries.find((x) => x.title === 'Tvaroh');
  assert.ok(f);
  assert.equal(f.items[0].grams, 250);
});

await test('leaving a changed editor asks', async () => {
  const id = (await today()).entries[0].id;
  await go(`/zaznam/${day()}/${id}`);
  await settled();
  await link('Upravit').click();
  await settled();
  await page.locator('#meal-title').fill('Jinak');
  await link('Zpět').click();
  await page.getByText('Odejít bez uložení?').waitFor();
  await button('Zůstat').click();
  await settled();
  assert.equal(await page.locator('#meal-title').inputValue(), 'Jinak');
  await link('Zpět').click();
  await button('Odejít').click();
  await settled();
  assert.match(page.url(), new RegExp(`/${id}$`));
});

await test('own foods and the label of a package', async () => {
  await go('/potraviny/nova');
  await settled();
  await page.locator('#food-name').fill('Tvarohový dezert');
  await page.getByLabel('Energie (kcal)').fill('120');
  await page.getByLabel('Tuky (g)').fill('3,4');
  await button('Uložit').click();
  await settled();
  await page.getByText('Tvarohový dezert').waitFor();
  await addPhotoEntry({ title: 'obal' });
  await sleep(1500);
  const e = (await today()).entries.find((x) => x.label);
  assert.ok(e, 'label');
  await go(`/zaznam/${day()}/${e.id}`);
  await page.getByText(/mezi vlastní potraviny\?/).waitFor();
  await page.locator('.question').getByRole('button', { name: 'Uložit' }).click();
  await settled();
  assert.equal((await api('GET', '/foods')).length, 2);
  assert.equal(await page.getByText(/mezi vlastní potraviny\?/).count(), 0);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  await settled();
  await button('Přidat položku').click();
  await page.locator('#add-search').fill('dezert');
  await page.locator('.offer').first().click();
  await settled();
  await button('Uložit').click();
  await settled();
  const f = (await today()).entries.find((x) => x.id === e.id);
  assert.equal(f.items.at(-1).fat, 3.4);
});

await startOver();

await test('a half-written meal: said, and can be started over', async () => {
  await go('/novy/' + day());
  await page.keyboard.press('Escape');
  await settled();
  assert.equal(await page.locator('.resumed').count(), 0);
  await page.locator('#meal-title').fill('Palačinky');
  await sleep(700);
  await page.reload();
  await page.getByText('Pokračuješ v rozepsaném jídle.').waitFor();
  await settled();
  if (await page.locator('dialog[open]').count()) await page.keyboard.press('Escape');
  assert.equal(await page.locator('#meal-title').inputValue(), 'Palačinky');
  await button('Začít znovu').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Nechat' }).click();
  assert.equal(await page.locator('#meal-title').inputValue(), 'Palačinky');
  await button('Začít znovu').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Začít znovu' }).click();
  await until(async () => assert.equal(await page.locator('#meal-title').inputValue(), ''));
  assert.equal(await page.locator('.resumed').count(), 0);
  await settled();
  if (await page.locator('dialog[open]').count()) await page.keyboard.press('Escape');
  await page.reload();
  await page.locator('#meal-title').waitFor();
  assert.equal(await page.locator('.resumed').count(), 0);
  assert.equal(await page.locator('#meal-title').inputValue(), '');
});

await startOver();

const saveBtn = () => button('Uložit', { exact: true });
/** Until an error like that stands somewhere on the page. */
const err = (pattern) =>
  untilTrue(async () =>
    (await page.locator('.error').allInnerTexts()).some((said) => pattern.test(said.replace(/\u00a0/g, ' '))),
  );

await test('by hand: kept over a reload and from the day, then once', async () => {
  await page.goto(network.url + `/#/novy/${day()}`);
  await page.locator('dialog').getByRole('searchbox').fill('Kaše');
  await page.locator('dialog').getByRole('button', { name: 'Nová položka' }).click();
  await page.getByLabel('Energie (kcal)').fill('250');
  await page.getByLabel('Tuky (g)').fill('4,5');
  await page.getByLabel('Gramy').fill('200');
  await page.getByLabel('Název jídla').fill('Snídaně u babičky');
  const chip = page.locator('.chip').first();
  if (await chip.count()) await chip.click();
  await settled();
  await page.reload();
  await page.getByLabel('Gramy').waitFor();
  assert.equal(await page.getByLabel('Gramy').inputValue(), '200');
  assert.equal(await page.getByLabel('Název jídla').inputValue(), 'Snídaně u babičky');
  const sum = await text('.items-sum');
  await page.goto('about:blank');
  await page.goto(network.url + '/#/');
  await page.waitForURL(/novy/);
  await page.getByLabel('Gramy').waitFor();
  assert.equal(await text('.items-sum'), sum);
  network.rule('POST', /^\/api\/entries$/, 'lose', 9);
  await saveBtn().click();
  await err(/neodpovídá/);
  network.clear();
  await page.reload();
  await page.getByLabel('Gramy').waitFor();
  await page.getByLabel('Gramy').fill('100');
  await saveBtn().click();
  await page.locator('.left').waitFor();
  const x = (await entries()).filter((e) => /babičky/.test(e.title));
  assert.equal(x.length, 1);
  assert.equal(x[0].items[0].grams, 100);
  await fresh();
  await settled();
  assert.ok(!page.url().includes('novy'));
});

await startOver();

await test('by hand: left for good is forgotten', async () => {
  await page.goto(network.url + `/#/novy/${day()}`);
  await page.locator('dialog').getByRole('searchbox').fill('Rohlík');
  await page.locator('dialog').getByRole('button', { name: 'Nová položka' }).click();
  await page.getByLabel('Energie (kcal)').fill('1');
  await sleep(500);
  await link('Zpět').click();
  await page.locator('dialog').getByRole('button', { name: 'Odejít' }).click();
  await page.locator('.left').waitFor();
  await settled();
  await fresh();
  await settled();
  assert.ok(!page.url().includes('novy'));
});

await end();
