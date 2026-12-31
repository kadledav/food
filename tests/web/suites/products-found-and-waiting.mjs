// Products found by their name whose values do not come at once.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, context, network, test, end, go, button, link, reads, settled } = await start();

const NAME = 'Instantní polévka, Hrnek';
const products = page.locator('.found-products .again');
const heading = page.locator('.answer-top h1');
const plain = async (locator) => (await locator.innerText()).replace(/\u00a0/g, ' ');
const isCalled = () => until(async () => assert.equal(await plain(heading), NAME));
const openIt = async () => {
  await products.filter({ hasText: NAME }).click();
  await page.waitForURL(/#\/scan\//);
};

await test('without a signal it is called as it was in the list', async () => {
  await go(`/again/${day()}`);
  await page.locator('#again-search').fill('polévka');
  await button('Hledat výrobky').click();
  await products.first().waitFor();
  await context.setOffline(true);
  await openIt();
  await isCalled();
  await reads(/Výrobek je uložený, hodnoty se zjistí samy/);
  // Nothing from the list is taken for its values.
  assert.equal(await button('Zapsat', { exact: true }).count(), 0);
  // The way back leads to the search, as long as the person is here.
  assert.match(await link('Zpět').getAttribute('href'), /search/);
  await page.evaluate(() => { location.hash = '#/'; });
  await until(async () => assert.match(await plain(page.locator('.meal-title').first()), /^Instantní polévka, Hrnek$/));
});

await test('opened from the day it leads back to the day', async () => {
  await context.setOffline(false);
  await page.locator('.meal', { hasText: NAME }).click();
  await page.waitForURL(/#\/scan\//);
  await page.locator('.advice').waitFor();
  assert.equal(await link('Zpět').getAttribute('href'), '#/');
  await button('Zahodit').click();
  await page.locator('.left-amount').waitFor();
  await settled();
});

await test('so it is when nobody can say what it is now', async () => {
  await page.route('**/api/barcodes/**', (route) => route.fulfill({ json: { state: 'unavailable', message: 'Teď to zjistit nejde.', product: null, amount: null } }));
  await go(`/again/${day()}/search/${encodeURIComponent('polévka')}`);
  await openIt();
  await reads(/Teď to zjistit nejde/);
  await isCalled();
  await page.unroute('**/api/barcodes/**');
  network.clear();
});

await end();
