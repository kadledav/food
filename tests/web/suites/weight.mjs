// The weight on a network that loses and delays: the last entered one holds.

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

for (const d of [-4, -3, -2, -1]) await api('PUT', '/weights/' + day(d), { kg: 77.5 });

await test('the older weight is late: the last entered one stays', async () => {
  await go('/prehled');
  network.rule('PUT', PUT, 'lose', 0);
  const lost = network.rule('PUT', PUT, 'cut', 1);
  const late = network.rule('PUT', PUT, 'late', 1, 3500);
  await weigh('77,1');
  await until(async () => assert.equal(late.hits, 1), 20000);
  assert.equal(await kgs(), '');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await weigh('76,9');
  await until(async () => assert.equal(await kgs(), '76.9'), 20000);
  await none();
  await sleep(4500);
  assert.equal(await kgs(), '76.9');
  assert.equal(lost.hits, 1);
});

await test('the same with the sheet closed during the first try', async () => {
  await go('/prehled');
  const late = network.rule('PUT', PUT, 'late', 1, 3000);
  await weigh('77,1');
  await until(async () => assert.equal(late.hits, 1));
  await page.keyboard.press('Escape');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await weigh('76,8');
  await until(async () => assert.equal(await kgs(), '76.8'), 15000);
  await sleep(3500);
  assert.equal(await kgs(), '76.8');
  await none();
});

await test('deleted while a correction is late: stays deleted', async () => {
  await go('/prehled');
  const late = network.rule('PUT', PUT, 'late', 1, 2500);
  await button('Opravit', { exact: true }).click();
  await page.locator('#weight').fill('77');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await until(async () => assert.equal(late.hits, 1));
  await page.keyboard.press('Escape');
  await button('Opravit', { exact: true }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Smazat' }).click();
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await none();
  await sleep(3000);
  assert.equal(await kgs(), '');
});

await test('the own late one is replaced without a question, a deleted one is asked about', async () => {
  await go('/prehled');
  network.rule('PUT', PUT, 'lose', 1);
  await weigh('76,7');
  await until(async () => assert.equal(await kgs(), '76.7'));
  await none();
  await weigh('76,6');
  await until(async () => assert.equal(await kgs(), '76.6'));
  await none();
  await api('DELETE', '/weights/' + day());
  await go('/prehled');
  await api('DELETE', '/weights/' + day(-1));
  await button('Opravit', { exact: true }).click();
  await page.locator('#weight').fill('76,4');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await page.getByText('Uložit 76,4 kg?').waitFor();
  await button('Ano, uložit').click();
  await until(async () => assert.equal(await kgs(-1), '76.4'));
  await none();
  await api('PUT', '/weights/' + day(-1), { kg: 77.5 });
});

await test('a weight tried and thrown away makes no takeback; the words count weights and the rest', async () => {
  await go('/prehled');
  network.rule('PUT', /\/weights\//, 'lose', 9);
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill('70,2');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await page.getByText('Váha čeká v telefonu').waitFor();
  network.down = true;
  await go('/');
  const words = await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    const f = await import('/js/format.js');
    const n = await q.countUnsent();
    return [
      n,
      f.unsentWords(n),
      f.unsentWords({ meals: 2, questions: 1, weights: 1, others: 2 }),
      f.unsentWords({ meals: 0, questions: 0, weights: 0, others: 5 }),
    ];
  });
  assert.equal(words[0].weights, 1);
  assert.equal(words[0].others, 0);
  assert.equal(words[1], '1\u00a0vážení'.replace('\u00a0', words[1][1]));
  const left = await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    const [w] = q.unsent('weight');
    await q.discard(w.key);
    return [q.unsent('weight').length, q.unsent('takeback').length];
  });
  assert.deepEqual(left, [0, 0]);
  network.down = false;
});

await end();
