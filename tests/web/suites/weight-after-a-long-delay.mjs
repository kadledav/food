// A weight that the network held for longer than the phone waited.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, go, button, dialogButton } = await start();

const PUT = /\/weights\//;
const kgs = async (offset = 0) => (await api('GET', `/weights?from=${day(offset)}&to=${day(offset)}`)).map(({ kg }) => kg).join();
const weigh = async (kg) => {
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill(kg);
  await dialogButton('Uložit').click();
};
/** Until no weight waits in the phone. */
const none = () => until(async () => assert.equal(await page.locator('.unsent-weight').count(), 0), 40_000);

await test('a request that the network held after the phone gave it up: refused by the server', async () => {
  await go('/prehled');
  const late = network.rule('PUT', PUT, 'late', 1, 24000);
  await weigh('77,1');
  await page.getByRole('dialog').waitFor({ state: 'detached', timeout: 9000 });
  assert.equal(late.hits, 1);
  await weigh('76,9');
  await until(async () => assert.equal(await kgs(), '76.9'), 30000);
  await none();
  await sleep(7000);
  assert.equal(await kgs(), '76.9');
  assert.equal(await page.locator('.unsent-weight').count(), 0);
});

await end();
