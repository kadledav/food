// The answers to "Můžu tohle?" and "Co si dát" are shown only as long as they hold.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  newPhone,
  test,
  end,
  api,
  entries,
  wipe,
  settled,
  go,
  fresh,
  button,
  text,
  online,
  setHidden,
  ask,
} = await start({ beforeEach: 'startOver' });

/** What only a verdict says. */
const NONE = /Tuk se vejde|Vejde se|V pohodě|Opatrně|zbude|Klidně|Radši ne|Můžeš|Do limitu/;
const askAnew = async (note, where = page) => {
  await go('/', where);
  return ask(note, { where });
};
/** Another page of the same person with a clock that can be moved: two hours pass, then there is no signal. */
const later = async (prepare, check) => {
  const phone = await newPhone({ storageState: await context.storageState() });
  const q = await phone.newPage();
  try {
    await q.clock.install();
    await q.goto(network.url);
    await q.locator('.left').waitFor();
    await q.clock.resume();
    await prepare(q);
    network.down = true;
    await setHidden(true, q);
    await q.clock.fastForward('02:00:00');
    await setHidden(false, q);
    const at = await text('#screen', q);
    await sleep(1500);
    await check(q, at);
  } finally {
    network.down = false;
    await phone.close();
  }
};
/** A meal that waits in the phone and does not get away. */
const queueMeal = () =>
  page.evaluate(async (date) => {
    const queue = await import('/js/queue.js');
    await queue.send({
      kind: 'again',
      source: { entry: 1 },
      title: 'x',
      totals: { kcal: 1, fat: 40, fat_high: 44 },
      factor: null,
      moment: { date, time: '08:00' },
    });
  }, day());
const dropQueued = () =>
  page.evaluate(async () => {
    const queue = await import('/js/queue.js');
    for (const { key } of queue.unsent('again')) await queue.discard(key);
  });

await test('Můžu tohle: a meal waiting here, one dish', async () => {
  await wipe();
  const a = await askAnew('abc');
  await settled();
  let x = await text();
  assert.match(x, NONE);
  network.down = true;
  await page.evaluate(async (date) => {
    const q = await import('/js/queue.js');
    await q.send({
      kind: 'again',
      source: { entry: 1 },
      title: 'x',
      totals: { kcal: 1, fat: 40, fat_high: 44 },
      factor: null,
      moment: { date, time: '08:00' },
    });
  }, day());
  await until(async () => assert.ok(!NONE.test(await text())), 3000);
  x = await text();
  assert.match(x, /g tuku/);
  await go('/');
  x = await text('.day');
  await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    for (const j of q.unsent('again')) await q.discard(j.key);
  });
  network.down = false;
  await online();
  await go(a);
  await until(async () => assert.match(await text(), NONE));
});

await test('Můžu tohle: the dish written without a signal keeps what was said about it', async () => {
  await wipe();
  await askAnew('abc');
  const word = (await text('.advice')).split(' | ')[0];
  network.down = true;
  await button('Dám si tohle').click();
  await button(/celá porce/).click();
  await page
    .getByText(/Zapíše se, až|Zapisuje se/)
    .first()
    .waitFor();
  await settled();
  const x = await text();
  assert.ok(x.includes(word));
  assert.match(x, /dnes zbývá/);
  network.down = false;
  await online();
  await page.getByText('Zapsáno').first().waitFor();
  await until(async () => assert.match(await text(), /dnes zbývá/));
  await wipe();
});

await test('Můžu tohle left open for two hours: one dish and a menu, and today', async () => {
  await wipe();
  for (const note of ['abc', 'listek'])
    await later(
      async (q) => {
        await askAnew(note, q);
        await until(async () => assert.match(await text('#screen', q), NONE));
      },
      async (q, at) => {
        assert.ok(!NONE.test(at), at);
        const x = await text('#screen', q);
        assert.ok(!NONE.test(x));
        assert.ok(!/Od nejvhodnějšího/.test(x));
      },
    );
  // On the day an answer that nobody has looked at yet.
  await later(
    async (q) => {
      await button('Jinak', {}, q).click();
      await q.locator('[aria-labelledby=ways-question]').getByRole('button', { name: 'Napsat' }).click();
      await q.locator('#note').fill('abc');
      await button('Zjistit', { exact: true }, q).click();
      await q.waitForURL(/#\/dotaz\//);
      await q.goto(network.url + '/#/');
      await sleep(2500);
      assert.match(await text('.meals', q), NONE);
    },
    async (q, at) => {
      const x = await text('.meals', q);
      assert.ok(!NONE.test(x));
      assert.ok(!/Můžu tohle.*(Tuk se vejde|Klidně|Radši ne)/.test(at));
    },
  );
});

await test('Co si dát and its line on today', async () => {
  await wipe();
  for (const d of [2, 3, 4])
    await api('POST', '/entries', {
      key: newKey(),
      date: day(-d),
      time: '12:00',
      meal: 'lunch',
      title: 'Polévka',
      flags: [],
      items: [item('polévka', 300, 120, 5, 15, 3)],
    });
  await fresh();
  await page.locator('[data-focus=offer]').waitFor();
  const wait = () =>
    page.evaluate(async (date) => {
      const q = await import('/js/queue.js');
      await q.send({
        kind: 'again',
        source: { entry: 1 },
        title: 'x',
        totals: { kcal: 1, fat: 40, fat_high: 44 },
        factor: null,
        moment: { date, time: '08:00' },
      });
    }, day());
  const drop = () =>
    page.evaluate(async () => {
      const q = await import('/js/queue.js');
      for (const j of q.unsent('again')) await q.discard(j.key);
    });
  network.down = true;
  await wait();
  await until(async () => assert.equal(await page.locator('[data-focus=offer]').count(), 0), 2000);
  await drop();
  network.down = false;
  await online();
  await until(async () => assert.equal(await page.locator('[data-focus=offer]').count(), 1));
  await go('/co-si-dat/lunch');
  await page.locator('.again').first().waitFor();
  network.rule('POST', /copy|entries$/, 'hold', 9);
  await wait();
  await until(async () => assert.equal(await page.locator('.again').count(), 0), 2000);
  network.clear();
  await drop();
  await until(async () => assert.equal(await page.locator('.again').count(), 1));
  await later(
    async (q) => {
      await q.goto(network.url + '/#/co-si-dat/lunch');
      await q.locator('.again').first().waitFor();
    },
    async (q, at) => {
      assert.ok(!/zbývá|Každé/.test(at), at);
      const x = await text('#screen', q);
      assert.match(x, /Bez signálu nejde zjistit/);
    },
  );
  await later(
    async (q) => {
      await q.locator('[data-focus=offer]').waitFor();
    },
    async (q, at) => {
      assert.ok(!/Co si dát/.test(at));
      assert.equal(await q.locator('[data-focus=offer]').count(), 0);
    },
  );
  for (const d of [2, 3, 4]) for (const e of await entries(-d)) await api('DELETE', '/entries/' + e.id);
});

await end();
