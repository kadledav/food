// A weight that has to be asked about: an unusual one, or one that another device wrote.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { weighing } from '../lib/weighing.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, settled, go, button, link, dialogButton } = await start();

const PUT = /\/weights\//;
const { kgs, weigh, allSent } = weighing({ page, api, button, dialogButton });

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
  await allSent();
  assert.equal(await kgs(), '');
  await go('/');
  assert.equal(await page.locator('.day-line').count(), 0);
});

await test('another device wrote meanwhile: asked, not overwritten; both answers', async () => {
  for (const yes of [false, true]) {
    await api('DELETE', '/weights/' + day()).catch(() => {});
    await go('/overview');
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
    await allSent();
    await until(async () => assert.equal(await kgs(), yes ? '77.1' : '76.9'));
  }
});

await test('with a signal: asked at once, no question about what the person has seen or written', async () => {
  await go('/overview');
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
  await go('/overview');
  network.rule('PUT', PUT, 'lose', 1);
  await weigh('77,4');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await allSent();
  assert.equal(await kgs(), '77.4');
});

await end();
