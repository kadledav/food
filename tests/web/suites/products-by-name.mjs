// Products that are found by their name, not by a barcode.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start, YOGURT } from '../lib/world.mjs';

const { page, context, network, test, end, api, entries, go, goAnew, button, link, reads, text, settled } = await start();

const field = page.locator('#again-search');
const search = button('Hledat výrobky');
const said = page.locator('.products [role="status"]');
const products = page.locator('.found-products .again');
const plain = async (locator) => (await locator.innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
/** What went to the server about products. */
const questions = [];
page.on('request', (request) => { if (request.url().endsWith('/products/search')) questions.push(request.postDataJSON()); });
/** The app asks others only so often, so each test that needs a new answer looks for something else. */
const saysItIs = (pattern) => until(async () => assert.match(await plain(said), pattern));

await test('the key of the keyboard looks for products as the button does, and nothing is denied meanwhile', async () => {
  await go(`/again/${day()}/search`);
  // Without the button there is nothing to do.
  await field.press('Enter');
  await field.fill('zzz nic');
  let release;
  const held = new Promise((resolve) => { release = resolve; });
  await page.route('**/products/search', async (route) => { await held; await route.continue(); });
  await page.locator('.empty').waitFor();
  assert.deepEqual(questions, []);
  await field.press('Enter');
  await saysItIs(/^Hledám výrobky…$/);
  assert.equal(await page.locator('.empty').count(), 0);
  await field.press('Enter');
  release();
  await page.locator('.empty').waitFor();
  assert.deepEqual(questions, [{ text: 'zzz nic' }]);
  await page.unroute('**/products/search');
  questions.length = 0;
});

await test('from the day to a written product', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Hledat', { exact: true }).click();
  await page.waitForURL(/search$/);
  await until(async () => assert.equal(await field.evaluate((one) => one === document.activeElement), true));
  assert.equal(await search.isVisible(), false, 'nothing to look for yet');
  await page.keyboard.type('jogurt');
  // What the phone knows is there at once, and nobody was asked by typing.
  await page.getByRole('heading', { name: 'Jednotlivé potraviny' }).waitFor();
  await settled();
  assert.deepEqual(questions, []);
  assert.match(await text('.ask-products'), /do Open Food Facts/);

  await search.click();
  await saysItIs(/^8 nalezených výrobků$/);
  assert.deepEqual(questions, [{ text: 'jogurt' }]);
  assert.equal(await said.evaluate((one) => one === document.activeElement), true);
  assert.equal(await search.count(), 0);
  const rows = await Promise.all((await products.all()).map(plain));
  assert.equal(rows[0], 'Bílý jogurt krémový 3 %, Luční | 3 g tuku, 66 kcal ve 100 g, balení 150 g');
  // The most of what the server calls doubtful is said too.
  assert.ok(rows.some((row) => /Jogurt bez viny.*0 g tuku \(možná až/.test(row)), rows.join('\n'));
  assert.ok(rows.some((row) => /Jogurt borůvka, Horska Mlekarna \| hodnoty nejsou uvedené$/.test(row)), rows.join('\n'));
  assert.match(await text('.products .credit'), /Open Food Facts, licence ODbL 1\.0\.$/);
  // The foods of the phone are still under them.
  assert.equal(await page.getByRole('heading', { name: 'Jednotlivé potraviny' }).isVisible(), true);

  await products.first().click();
  await page.waitForURL(/#\/scan\//);
  await page.locator('.advice').waitFor();
  await reads(/Bílý jogurt krémový/);
  // Back to what was found, without another question.
  await link('Zpět').click();
  await page.waitForURL(/search\/jogurt$/);
  assert.equal(await field.inputValue(), 'jogurt');
  assert.equal(await products.count(), 8);
  assert.equal(questions.length, 1);

  await products.first().click();
  await page.waitForURL(/#\/scan\//);
  await page.locator('.advice').waitFor();
  await button('Zapsat', { exact: true }).click();
  await until(async () => assert.equal((await entries()).length, 1));
  const [{ items: [item] }] = await entries();
  assert.deepEqual([item.source, item.code, item.grams], ['open_food_facts', YOGURT, 150]);
  await page.waitForURL((url) => !url.hash.startsWith('#/scan'));
});

await test('the way back of the browser leads to the results too', async () => {
  await go(`/again/${day()}/search/jogurt`);
  await saysItIs(/nalezených/);
  await products.nth(1).click();
  await page.waitForURL(/#\/scan\//);
  await page.goBack();
  await page.waitForURL(/search\/jogurt$/);
  await until(async () => assert.equal(await products.count(), 8));
});

await test('other words are another question', async () => {
  await go(`/again/${day()}`);
  await field.fill('jogurt');
  await until(async () => assert.equal(await products.count(), 8));
  const before = questions.length;
  await field.fill('jogurt x');
  // A single letter is no word to look for, but the answer was for other ones.
  await search.waitFor();
  assert.equal(await products.count(), 0);
  await field.fill('  JOGURT ');
  await until(async () => assert.equal(await products.count(), 8));
  await field.fill('j');
  await until(async () => assert.equal(await page.locator('.products').isVisible(), false));
  assert.equal(questions.length, before);
});

await test('nothing found is said, and what the phone knows stays', async () => {
  await go(`/again/${day()}`);
  await field.fill('rohlík');
  await search.click();
  await saysItIs(/Takový výrobek Open Food Facts nezná/);
  assert.equal(await search.count(), 0);
  await page.getByRole('heading', { name: 'Jednotlivé potraviny' }).waitFor();
});

await test('without a signal the button says what it needs', async () => {
  await go(`/again/${day()}`);
  await field.fill('tvaroh');
  await search.waitFor();
  await context.setOffline(true);
  await until(async () => assert.equal(await search.isDisabled(), true));
  assert.match(await text('.ask-products'), /jen s připojením/);
  await page.getByRole('heading', { name: 'Jednotlivé potraviny' }).waitFor();
  await context.setOffline(false);
  await until(async () => assert.equal(await search.isDisabled(), false));
  // The phone may not know about it.
  network.rule('POST', /products\/search/, 'cut', 9);
  await search.click();
  await saysItIs(/Server neodpovídá/);
  await search.waitFor();
  network.rules = [];
});

await test('a product goes into a meal put together by hand', async () => {
  const before = questions.length;
  await goAnew(`/new-entry/${day()}`);
  await page.locator('#add-search').fill('sušenky');
  await search.click();
  await saysItIs(/^1 nalezený výrobek$/);
  assert.equal(questions.length, before + 1);
  await products.first().click();
  await page.locator('dialog').waitFor({ state: 'detached' });
  await reads(/125 kcal, 6 g tuku/);
  await button('Uložit').click();
  // Saving leads home; going on before that would be overtaken by it.
  await page.locator('.left-amount').waitFor();
  await until(async () => assert.equal((await entries()).length, 2));
  const { items: [item] } = (await entries()).find(({ title }) => /sušenky/i.test(title));
  assert.deepEqual([item.source, item.code, item.grams, item.fat], ['open_food_facts', '8590000000022', 25, 6]);
});

await test('what the package does not say has to be filled in', async () => {
  await goAnew(`/new-entry/${day()}`);
  await page.locator('#add-search').fill('šunka');
  // The server allows one person five questions in a minute.
  await search.click();
  await saysItIs(/^1 nalezený výrobek$/);
  assert.match(await plain(products.first()), /Šunka od kosti, Podhorská \| tuk není uvedený, 112 kcal ve 100 g, balení 100 g/);
  await products.first().click();
  await page.locator('dialog').waitFor({ state: 'detached' });
  await reads(/Doplň hodnoty/);
  await reads(/Neví se\. Zadej aspoň odhad/);
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  await page.getByLabel('Tuky (g)').fill('3');
  await button('Uložit').click();
  // Saving leads home; going on before that would be overtaken by it.
  await page.locator('.left-amount').waitFor();
  await until(async () => assert.equal((await entries()).length, 3));
});

await test('too many questions are refused with a sentence', async () => {
  await go(`/again/${day()}`);
  await field.fill('čokoláda');
  await search.click();
  await saysItIs(/teď moc|1 nalezený/);
  await field.fill('dost');
  await search.click();
  await saysItIs(/Hledání v Open Food Facts je teď moc\. Zkus to za minutu/);
  // It can be tried again, and what is known still works.
  await search.waitFor();
  await field.fill('jogurt');
  await search.click();
  await saysItIs(/nalezených/);
  assert.deepEqual((await api('POST', '/products/search', { text: 'jogurt' })).state, 'found');
});

await end();
