// A weight written without a signal: kept, sent once, and asked about when it is unusual.

import assert from 'node:assert/strict';

import { day, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, settled, button, dialogButton, reads } = await start();

const kgs = async (offset = 0) => (await api('GET', `/weights?from=${day(offset)}&to=${day(offset)}`)).map(({ kg }) => kg).join();
const weigh = async (kg) => {
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill(kg);
  await dialogButton('Uložit').click();
};

await test('kept over a reload, sent once', async () => {
  await page.goto(network.url + '/#/prehled');
  await page.locator('.overview').waitFor();
  await settled();
  network.down = true;
  await weigh('70,4');
  await page.getByText('Váha čeká v telefonu').waitFor();
  await settled();
  await page.reload();
  await page.locator('.unsent-weight').waitFor();
  await weigh('70,2');
  await settled();
  assert.equal(await page.locator('.unsent-weight').count(), 1);
  network.down = false;
  await untilTrue(async () => /70\.2/.test(await kgs()), 40000);
  await untilTrue(async () => (await page.locator('.unsent-weight').count()) === 0);
  await reads(/70,2 kg/, '.overview');
});

await test('an unusual one: asked later', async () => {
  for (const d of [-1, -2, -3]) await api('PUT', '/weights/' + day(d), { kg: 70 });
  await page.goto(network.url + '/#/prehled');
  await page.locator('.overview').waitFor();
  network.down = true;
  await weigh('110');
  await page.getByText('Váha čeká v telefonu').waitFor();
  network.down = false;
  await button('Ano, uložit').waitFor({ timeout: 40000 });
  assert.ok(!/110/.test(await kgs()));
  await button('Ano, uložit').click();
  await untilTrue(async () => /110/.test(await kgs()));
  await weigh('70,3');
  if (await button('Ano, uložit').count()) await button('Ano, uložit').click();
  await untilTrue(async () => /70\.3/.test(await kgs()));
});

await end();
