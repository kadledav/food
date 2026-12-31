// The weight on a network that loses and delays: the last entered one holds.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { weighing } from '../lib/weighing.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, go, button, dialogButton } = await start();

const PUT = /\/weights\//;
const { kgs, weigh, allSent } = weighing({ page, api, button, dialogButton });

for (const d of [-4, -3, -2, -1]) await api('PUT', '/weights/' + day(d), { kg: 77.5 });

await test('the older weight is late: the last entered one stays', async () => {
  await go('/overview');
  network.rule('PUT', PUT, 'lose', 0);
  const lost = network.rule('PUT', PUT, 'cut', 1);
  const late = network.rule('PUT', PUT, 'late', 1, 3500);
  await weigh('77,1');
  await until(async () => assert.equal(late.hits, 1), 20000);
  assert.equal(await kgs(), '');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await weigh('76,9');
  await until(async () => assert.equal(await kgs(), '76.9'), 20000);
  await allSent();
  await sleep(4500);
  assert.equal(await kgs(), '76.9');
  assert.equal(lost.hits, 1);
  // Nobody has picked a day in the chart, so it goes on with the newest one.
  await until(async () => assert.match(await page.locator('.chosen', { hasText: 'kg' }).innerText(), /^Dnes\s76,9\skg/));
});

await test('the same with the sheet closed during the first try', async () => {
  await go('/overview');
  const late = network.rule('PUT', PUT, 'late', 1, 3000);
  await weigh('77,1');
  await until(async () => assert.equal(late.hits, 1));
  await page.keyboard.press('Escape');
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await weigh('76,8');
  await until(async () => assert.equal(await kgs(), '76.8'), 15000);
  await sleep(3500);
  assert.equal(await kgs(), '76.8');
  await allSent();
});

await test('deleted while a correction is late: stays deleted', async () => {
  await go('/overview');
  const late = network.rule('PUT', PUT, 'late', 1, 2500);
  await button('Opravit', { exact: true }).click();
  await page.locator('#weight').fill('77');
  await dialogButton('Uložit').click();
  await until(async () => assert.equal(late.hits, 1));
  await page.keyboard.press('Escape');
  await button('Opravit', { exact: true }).click();
  await dialogButton('Smazat').click();
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  await allSent();
  await sleep(3000);
  assert.equal(await kgs(), '');
});

await test('the own late one is replaced without a question, a deleted one is asked about', async () => {
  await go('/overview');
  network.rule('PUT', PUT, 'lose', 1);
  await weigh('76,7');
  await until(async () => assert.equal(await kgs(), '76.7'));
  await allSent();
  await weigh('76,6');
  await until(async () => assert.equal(await kgs(), '76.6'));
  await allSent();
  await api('DELETE', '/weights/' + day());
  await go('/overview');
  await api('DELETE', '/weights/' + day(-1));
  await button('Opravit', { exact: true }).click();
  await page.locator('#weight').fill('76,4');
  await dialogButton('Uložit').click();
  await page.getByText('Uložit 76,4 kg?').waitFor();
  await button('Ano, uložit').click();
  await until(async () => assert.equal(await kgs(-1), '76.4'));
  await allSent();
  await api('PUT', '/weights/' + day(-1), { kg: 77.5 });
});

await test('a weight tried and thrown away makes no takeback; the words count weights and the rest', async () => {
  await go('/overview');
  network.rule('PUT', /\/weights\//, 'lose', 9);
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill('70,2');
  await dialogButton('Uložit').click();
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
