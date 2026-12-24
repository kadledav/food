// A weight that has to be asked about: an unusual one, or one that another device wrote.

import assert from 'node:assert/strict';

import { day, until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, settled, go, startOver, button, link, dialogButton, reads } = await start();

const PUT = /\/weights\//;
const kgs = async (offset = 0) => (await api('GET', `/weights?from=${day(offset)}&to=${day(offset)}`)).map(({ kg }) => kg).join();
const weigh = async (kg) => {
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill(kg);
  await dialogButton('Uložit').click();
};
/** Until no weight waits in the phone. */
const none = () => until(async () => assert.equal(await page.locator('.unsent-weight').count(), 0), 40_000);

for (const d of [-4, -3, -2, -1]) await api('PUT', '/weights/' + day(d), { kg: 77.5 });

await test('an unusual one that waited: the day leads to it', async () => {
  await go('/');
  network.down = true;
  await button('Jinak').click();
  await weigh('110');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal(await page.locator('.day-line').count(), 0);
  network.down = false;
  await page.getByText('Váha 110 kg čeká na tvoje rozhodnutí').waitFor({ timeout: 40000 });
  await link('Rozhodnout').click();
  await button('Ano, uložit').waitFor();
  const box = await until(async () => {
    const x = await page.locator('.unsent-weight').boundingBox();
    assert.ok(x);
    return x;
  });
  assert.ok(box.y > 0 && box.y < 500, box.y);
  await button('Zahodit').click();
  await none();
  assert.equal(await kgs(), '');
  await go('/');
  assert.equal(await page.locator('.day-line').count(), 0);
});

await test('another device wrote meanwhile: asked, not overwritten; both answers', async () => {
  for (const yes of [false, true]) {
    await api('DELETE', '/weights/' + day()).catch(() => {});
    await go('/prehled');
    network.down = true;
    await weigh('77,1');
    await page.getByRole('dialog').waitFor({ state: 'detached' });
    await page.getByText('Váha čeká v telefonu').waitFor();
    await api('PUT', '/weights/' + day(), { kg: 76.9 });
    network.down = false;
    await page.getByText('Pro ten den je mezitím uložená jiná váha, 76,9 kg.').waitFor({ timeout: 40000 });
    assert.equal(await kgs(), '76.9');
    if (yes) {
      await page.reload();
      await button('Ano, přepsat').click();
    } else await button('Zahodit').click();
    await none();
    await until(async () => assert.equal(await kgs(), yes ? '77.1' : '76.9'));
  }
});

await test('with a signal: asked at once, no question about what the person has seen or written', async () => {
  await go('/prehled');
  await api('PUT', '/weights/' + day(), { kg: 76.5 });
  await weigh('77,2');
  await page.getByText('Přepsat na 77,2 kg?').waitFor();
  assert.equal(await page.locator('.unsent-weight').count(), 0);
  await button('Ano, přepsat').click();
  await until(async () => assert.equal(await kgs(), '77.2'));
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await settled();
  await weigh('77,3');
  await until(async () => assert.equal(await kgs(), '77.3'));
  await page.getByRole('dialog').waitFor({ state: 'detached', timeout: 3000 });
  await go('/prehled');
  network.rule('PUT', PUT, 'lose', 1);
  await weigh('77,4');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await none();
  assert.equal(await kgs(), '77.4');
});

await startOver();

await test('weight without a signal: kept over a reload, sent once', async () => {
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

await test('weight without a signal, an unusual one: asked later', async () => {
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
