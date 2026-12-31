// A product that nobody knows: its values are copied from the package, also
// without a signal, and the meal is written with them.

import assert from 'node:assert/strict';

import { unknownCode } from '../lib/codes.mjs';
import { sleep, until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const {
  page, network, test, end, api, entries, startOver, fresh, button, link, reads, text, online, typeCode,
} = await start();

const foods = () => api('GET', '/foods');
const theEntry = async () => (await untilTrue(async () => (await entries()).length === 1 && entries()))[0];
const VALUES = { 'Energie (kcal)': '66', 'Tuky (g)': '3', 'Bílkoviny (g)': '4,1', 'Sacharidy (g)': '5,2' };

let code;
const testProduct = (name, body) => test(name, async () => {
  await startOver();
  code = unknownCode();
  await body();
});

/** The form with the values of the package, filled in and saved. */
const copyValues = async (name, more = {}) => {
  await link('Opsat z obalu').click();
  await page.getByLabel('Název', { exact: true }).fill(name);
  for (const [label, value] of Object.entries({ ...VALUES, ...more })) await page.getByLabel(label).fill(value);
  await button('Uložit', { exact: true }).click();
};
const productIsShown = () => page.waitForURL(/scan\/[\w-]+$/);
const writeIt = async () => {
  await button('Zapsat', { exact: true }).click();
  await page.locator('.just-written .written').waitFor();
};
const signalIsBack = async () => {
  network.down = false;
  await online();
};

await testProduct('without a signal: the code, its values, the meal; the server gets them in this order', async () => {
  network.down = true;
  await typeCode(code);
  await reads(/Čeká na signál/);
  await copyValues('Tvaroh Hrudka');
  await productIsShown();
  await page.getByLabel('Jiné množství').fill('200');
  await reads(/132 kcal/);
  await writeIt();
  await page.reload();
  await page.locator('.left').waitFor();
  network.seen = [];
  await signalIsBack();

  const entry = await theEntry();
  const [food, ...others] = await foods();
  assert.equal(others.length, 0);
  assert.deepEqual([food.name, food.codes, food.per_100.fat], ['Tvaroh Hrudka', [code], 3]);
  const [{ grams, fat, source, code: written }] = entry.items;
  assert.deepEqual([entry.items.length, grams, fat, source, written], [1, 200, 6, 'own_food', code]);
  assert.deepEqual(network.seen.filter((one) => one.startsWith('POST')), ['POST /api/foods', 'POST /api/entries']);
});

await testProduct('lost answers write nothing twice', async () => {
  await typeCode(code);
  const lostFood = network.rule('POST', /\/foods/, 'lose');
  const lostMeal = network.rule('POST', /\/entries/, 'lose');
  await copyValues('Tvaroh Hrudka');
  await productIsShown();
  await button('Zapsat', { exact: true }).click();
  await untilTrue(async () => (await entries()).length === 1, 25_000);
  await page.locator('[data-focus^=entry-]').waitFor({ timeout: 25_000 });
  // For another try that must not come.
  await sleep(4000);
  assert.deepEqual([lostFood.hits, lostMeal.hits], [1, 1]);
  assert.deepEqual([(await foods()).length, (await entries()).length], [1, 1]);
});

await testProduct('with a signal it is judged as soon as it is saved', async () => {
  await typeCode(code);
  await copyValues('Tvaroh Hrudka');
  await productIsShown();
  await reads(/Je v tom něco z tohohle/);
  await reads(/Tuk se vejde/);
  await button('nic z toho').click();
  await reads(/V pohodě/);
  await writeIt();
  assert.deepEqual((await theEntry()).flags, []);
});

await testProduct('a taken name is said in the form, saving again replaces that food', async () => {
  await api('POST', '/foods', { name: 'Tvaroh Hrudka', per_100: { kcal: 90, protein: 10, carbs: 3, fat: 5 } });
  await typeCode(code);
  await copyValues('Tvaroh Hrudka');
  await reads(/už máš/);
  await button('Uložit', { exact: true }).click();
  await productIsShown();
  const all = await foods();
  assert.deepEqual([all.length, all[0].per_100.fat, all[0].codes], [1, 3, [code]]);
});

await testProduct('a name refused only after the meal was written is put right on the day', async () => {
  await api('POST', '/foods', { name: 'Tvaroh Hrudka', per_100: { kcal: 90, protein: 10, carbs: 3, fat: 5 } });
  await fresh();
  network.down = true;
  await typeCode(code);
  await copyValues('Tvaroh Hrudka');
  await productIsShown();
  await writeIt();
  await signalIsBack();
  await reads(/Nezapsalo se/);
  await theEntry();
  await button('Upravit').click();
  await page.waitForURL(/package\//);
  await page.getByLabel('Název', { exact: true }).fill('Tvaroh Hrudka měkký');
  await button('Uložit', { exact: true }).click();
  await page.waitForURL(/#\/$/);
  assert.deepEqual((await foods()).map(({ name }) => name).sort(), ['Tvaroh Hrudka', 'Tvaroh Hrudka měkký']);
  await until(async () => assert.doesNotMatch(await text(), /Nezapsalo/));
});

await testProduct('impossible values: one correction puts the meal right too', async () => {
  network.down = true;
  await typeCode(code);
  await copyValues('Tvaroh Hrudka', { 'Tuky (g)': '130' });
  await productIsShown();
  await writeIt();
  await signalIsBack();
  await page.locator('.queued', { hasText: 'Hodnoty z' }).getByRole('button', { name: 'Upravit' }).click();
  await page.waitForURL(/package\//);
  await page.getByLabel('Tuky (g)').fill('13');
  await button('Uložit', { exact: true }).click();
  await page.waitForURL(/#\/$/);
  const { items: [item] } = await theEntry();
  assert.deepEqual([item.fat, item.code, (await foods()).length], [13, code, 1]);
});

await testProduct('an own food is known also without a signal', async () => {
  await api('POST', '/foods', { name: 'Domácí granola', per_100: { kcal: 430, protein: 10, carbs: 55, fat: 17 }, flags: [], codes: [code] });
  await fresh();
  network.down = true;
  await typeCode(code);
  await reads(/Domácí granola/);
  await page.getByLabel('Jiné množství').fill('50');
  await reads(/215 kcal/);
  await writeIt();
  await signalIsBack();
  const { flags, items: [item] } = await theEntry();
  assert.deepEqual([item.source, item.code, item.fat, flags], ['own_food', code, 8.5, []]);
});

const HAM = '8590000000046';
/** "Doplnit podle obalu" of a product whose fat Open Food Facts does not know. */
const fillIn = async (fat) => {
  await page.getByLabel('Tuky (g)').fill(fat);
  await button('Uložit', { exact: true }).click();
  await productIsShown();
};

await testProduct('a known product without its fat: filled in without a signal, eaten, and there once', async () => {
  await typeCode(HAM);
  await reads(/chybí/);
  network.down = true;
  await link('Opsat z obalu').click();
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '112');
  await fillIn('3');
  // What is printed on the package is known still.
  await button(/celé balení/).click();
  await reads(/112 kcal/);
  // One more look at the package, before the first values could leave.
  await link('Upravit').click();
  await fillIn('4');
  await reads(/4 g tuku/);
  await writeIt();
  await page.reload();
  await page.locator('.left').waitFor();
  await signalIsBack();
  const { items: [item], flags } = await theEntry();
  const all = await foods();
  assert.deepEqual([all.length, all[0].per_100.fat, all[0].codes], [1, 4, [HAM]]);
  assert.deepEqual([item.fat, item.grams, item.source, flags], [4, 100, 'own_food', null]);
});

await testProduct('the answer to the values is lost and they are put right meanwhile: one food, with the later ones', async () => {
  await typeCode(HAM);
  await reads(/chybí/);
  const lost = network.rule('POST', /\/foods/, 'lose', 2);
  await link('Opsat z obalu').click();
  await fillIn('3');
  await untilTrue(async () => lost.hits > 0);
  await link('Upravit').click();
  await fillIn('4');
  await until(async () => {
    const all = await foods();
    assert.deepEqual([all.length, all[0].per_100.fat], [1, 4]);
  }, 25_000);
  // For another try that must not come.
  await sleep(3000);
  assert.equal((await foods()).length, 1);
});

await end();
