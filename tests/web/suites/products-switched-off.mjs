// Open Food Facts switched off in the app.

import assert from 'node:assert/strict';

import { start, YOGURT } from '../lib/world.mjs';

const { page, test, end, go, button, link, typeCode } = await start({ productsAreOn: false });

await test('a sentence and the way by the package', async () => {
  await typeCode(YOGURT);
  await link('Opsat z obalu').waitFor();
  assert.equal(await button('Zapsat').count(), 0);
});

await test('the search has only what the phone knows', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Hledat', { exact: true }).click();
  await page.locator('#again-search').fill('jogurt');
  await page.getByRole('heading', { name: 'Jednotlivé potraviny' }).waitFor();
  assert.equal(await button('Hledat výrobky').count(), 0);
});

await end();
