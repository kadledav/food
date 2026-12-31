// A weight that the network held for longer than the phone waited.

import assert from 'node:assert/strict';

import { sleep, until } from '../lib/time.mjs';
import { weighing } from '../lib/weighing.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, go, button, dialogButton } = await start();

const PUT = /\/weights\//;
const { kgs, weigh, allSent } = weighing({ page, api, button, dialogButton });

await test('a request that the network held after the phone gave it up: refused by the server', async () => {
  await go('/overview');
  const late = network.rule('PUT', PUT, 'late', 1, 24000);
  await weigh('77,1');
  await page.getByRole('dialog').waitFor({ state: 'detached', timeout: 9000 });
  assert.equal(late.hits, 1);
  await weigh('76,9');
  await until(async () => assert.equal(await kgs(), '76.9'), 30000);
  await allSent();
  await sleep(7000);
  assert.equal(await kgs(), '76.9');
  assert.equal(await page.locator('.unsent-weight').count(), 0);
});

await end();
