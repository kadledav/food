// Products found by their name that go into a meal put together by hand: what
// is doubtful about them must not get lost on the way.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, entries, goAnew, button, settled } = await start({ beforeEach: 'startOver' });

const field = page.locator('#add-search');
const search = button('Hledat výrobky');
const said = page.locator('.products [role="status"]');
const products = page.locator('.found-products .again');
const row = page.locator('.item-edit');
const warning = row.locator('.doubts');
const weight = page.getByLabel('Gramy');
const plain = async (locator) => (await locator.innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const saysItIs = (pattern) => until(async () => assert.match(await plain(said), pattern));
const sums = (pattern) => until(async () => assert.match(await plain(page.locator('.items-sum')), pattern));
/** What went to the server; the app asks others for one person only five times a minute. */
const questions = [];
page.on('request', (request) => { if (request.url().endsWith('/products/search')) questions.push(request.postDataJSON().text); });

const look = async (text) => {
  await field.fill(text);
  await search.or(products.first()).first().waitFor();
  if (await search.count()) await search.click();
};
const choose = async (text, name) => {
  await look(text);
  await products.filter({ hasText: name }).click();
  await page.locator('dialog').waitFor({ state: 'detached' });
};
const save = async () => {
  await button('Uložit').click();
  await page.locator('.left-amount').waitFor();
  await settled();
};

await test('accents make other words, and the ones that were meant are offered', async () => {
  await goAnew(`/novy/${day()}`);
  await field.fill('cocka');
  await search.click();
  await saysItIs(/nezná.*Možná hledáš „čočka“\.$/);
  await field.fill('čočka');
  await search.click();
  await saysItIs(/nezná(?!.*Možná)/);
  assert.deepEqual(questions, ['cocka', 'čočka']);
  // The same words are no other question.
  await field.fill(' ČOČKA ');
  await saysItIs(/nezná/);
  assert.equal(await search.count(), 0);
  // Somebody may have added it meanwhile.
  await page.evaluate(() => {
    const now = Date.now.bind(Date);
    Date.now = () => now() + 11 * 60_000;
  });
  await field.fill('cocka');
  await search.waitFor();
});

await test('a doubt goes along with the product', async () => {
  await goAnew(`/novy/${day()}`);
  await choose('polévka', 'Hrášková polévka');
  const doubt = await plain(warning);
  assert.match(doubt, /^Porce má stejná čísla jako 100 g/);
  // It is kept with what is half written.
  await page.waitForTimeout(600);
  await page.reload();
  await warning.waitFor();
  assert.equal(await plain(warning), doubt);
  // It is over when the person has written what counts.
  await button('Hodnoty').click();
  await page.getByLabel('Tuky (g)').fill('4');
  assert.equal(await warning.count(), 1);
  await page.getByLabel('Energie (kcal)').fill('120');
  await until(async () => assert.equal(await warning.count(), 0));
});

await test('the amount of prepared food is said to be that', async () => {
  await goAnew(`/novy/${day()}`);
  await choose('polévka', 'Instantní polévka');
  assert.match(await plain(warning), /hotové jídlo/);
  assert.equal(await weight.inputValue(), '250');
  await button('Přidat položku').click();
  // Of this one nobody knows how much it is, so no number is made up.
  await choose('kakao', 'Kakao, Kakaovka');
  const cocoa = row.last();
  assert.match(await plain(cocoa), /hotové jídlo/);
  assert.match(await plain(cocoa), /Zadej množství/);
  await sums(/něco ještě chybí/);
  assert.equal(await cocoa.getByLabel('Gramy').inputValue(), '');
  await cocoa.getByLabel('Gramy').fill('200');
  await sums(/252 kcal/);
});

await test('what was said before a product of unknown contents does not calm', async () => {
  await goAnew(`/novy/${day()}`);
  await button('Nová položka').click();
  await page.getByLabel('Název', { exact: true }).fill('Suchar');
  await page.getByLabel('Energie (kcal)').fill('40');
  await page.getByLabel('Tuky (g)').fill('1');
  const none = button('nic z toho');
  await none.click();
  assert.equal(await none.getAttribute('aria-pressed'), 'true');
  await button('Přidat položku').click();
  await choose('jogurt', 'Jogurt bez viny');
  // 0 g is only what the package says.
  assert.match(await plain(row.last()), /až 3 g tuku/);
  assert.match(await plain(warning), /tuku tedy může být víc/);
  assert.equal(await none.getAttribute('aria-pressed'), 'false');
  await save();
  const [entry] = await entries();
  assert.deepEqual([entry.flags, entry.verdict.level], [null, 'careful']);
  assert.ok(entry.items[1].fat === 0 && entry.items[1].fat_high > 3, JSON.stringify(entry.items[1]));
});

await test('the values of its label go along, also when it is half written', async () => {
  await goAnew(`/novy/${day()}`);
  await choose('jogurt', 'Bílý jogurt krémový');
  await page.waitForTimeout(600);
  await page.reload();
  await sums(/99 kcal/);
  await save();
  const [{ items: [yogurt], totals }] = await entries();
  assert.deepEqual([yogurt.grams, yogurt.saturated_fat, yogurt.sugars, yogurt.salt], [150, 2.9, 7.8, 0.15]);
  assert.equal(totals.at_least, undefined);
});

await test('a product that cannot be had is named, with a way on', async () => {
  await goAnew(`/novy/${day()}`);
  await look('jogurt');
  await products.filter({ hasText: 'Jogurt borůvka' }).click();
  await saysItIs(/^U „Jogurt borůvka, Horska Mlekarna“ Open Food Facts hodnoty nemá\. Dej „Nová položka“/);
  await page.route('**/api/barcodes/**', (route) => route.fulfill({ json: { state: 'unavailable', message: 'Kód teď zjistit nejde.', product: null, amount: null } }));
  await products.first().click();
  await saysItIs(/^„Bílý jogurt.*“ se teď nepodařilo načíst\./);
  await page.unroute('**/api/barcodes/**');
});

await end();
