// Open Food Facts switched off in the app.

import assert from 'node:assert/strict';

import { start, YOGURT } from '../lib/world.mjs';

const { button, end, link, test, typeCode } = await start({ productsAreOn: false });

await test('a sentence and the way by the package', async () => {
  await typeCode(YOGURT);
  await link('Doplnit podle obalu').waitFor();
  assert.equal(await button('Zapsat').count(), 0);
});

await end();
