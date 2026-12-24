// The verdict of a product is shown only as long as it holds.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start, item, YOGURT, BISCUITS } from '../lib/world.mjs';

const {
  browser,
  context,
  page,
  network,
  newPhone,
  test,
  end,
  addEntry,
  wipe,
  settled,
  go,
  fresh,
  button,
  text,
  online,
  setHidden,
  typeCode,
  ask,
} = await start({ beforeEach: 'startOver' });

/** What only a verdict says. */
const NONE = /Tuk se vejde|Vejde se|V pohodě|Opatrně|zbude|Klidně|Radši ne|Můžeš|Do limitu/;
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

await test('a meal waiting here: the next product says no verdict, then it does', async () => {
  await wipe();
  await addEntry(0, '00:01', 'late_snack', 'Ráno', [item('x', 100, 100, 1, 1, 2)]);
  network.down = true;
  const A = await typeCode(BISCUITS);
  await settled();
  const Y = await typeCode(YOGURT);
  await settled();
  await go('/');
  network.down = false;
  await online();
  await until(async () => assert.ok(!/Hledá|Čeká/.test(await text('.meals'))));
  network.down = true;
  await go(A);
  await page.locator('#product-amount').fill('200');
  await sleep(900);
  await button('Zapsat', { exact: true }).click();
  await settled();
  assert.match(await text('.left'), /0 g|přes/);
  await go(Y);
  await page.locator('#product-amount').waitFor();
  await settled();
  const x = await text();
  assert.ok(!NONE.test(x));
  assert.match(x, /přijde se signálem/);
  assert.match(x, /5 g tuku/);
  network.down = false;
  await online();
  await until(async () => assert.match(await text(), /Radši ne/));
  assert.match(await text(), /přes limit/);
  await button('Zahodit')
    .click()
    .catch(() => {});
  await wipe();
});

await test('a write that ends while the product is open: asked again', async () => {
  await wipe();
  network.rule('POST', /entries$/, 'slow', 1, 2500);
  await typeCode(BISCUITS);
  await page.locator('.advice').waitFor();
  await page.locator('#product-amount').fill('200');
  await sleep(900);
  await button('Zapsat', { exact: true }).click();
  await typeCode(YOGURT);
  await page.locator('#product-amount').waitFor();
  await settled();
  const x = await text();
  assert.ok(!NONE.test(x), x);
  await until(async () => assert.match(await text(), /Radši ne/));
  await wipe();
});

await test('one deleted here without a signal: no verdict either', async () => {
  await wipe();
  const Y = await typeCode(YOGURT);
  await page.locator('.advice').waitFor();
  await settled();
  assert.match(await text(), /Tuk se vejde/);
  network.down = true;
  await page.evaluate(
    async ([id, date]) => {
      const q = await import('/js/queue.js');
      await q.send({
        kind: 'again',
        source: { entry: 1 },
        title: 'x',
        totals: { kcal: 1, fat: 1, fat_high: 1 },
        factor: null,
        moment: { date, time: '08:00' },
      });
    },
    [1, day()],
  );
  await until(async () => assert.ok(!NONE.test(await text())), 3000);
  await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    for (const j of q.unsent('again')) await q.discard(j.key);
  });
  network.down = false;
  await online();
  await until(async () => assert.match(await text(), /Tuk se vejde/));
});

await test('a product left open for two hours without a signal', async () => {
  await wipe();
  await later(
    async (q) => {
      await typeCode(YOGURT, q);
      await q.locator('.advice').waitFor();
      await settled();
      assert.match(await text('#screen', q), /Tuk se vejde/);
    },
    async (q, at) => {
      assert.ok(!NONE.test(at));
      const x = await text('#screen', q);
      assert.ok(!NONE.test(x));
      assert.match(x, /Naposledy posouzeno/);
      assert.match(x, /5 g tuku/);
      network.down = false;
      await q.evaluate(() => dispatchEvent(new Event('online')));
      await until(async () => assert.match(await text('#screen', q), /Tuk se vejde/));
    },
  );
});

await test('without any event the timer notices, with a signal it stays fresh', async () => {
  const x = await browser.newContext({
    viewport: { width: 402, height: 874 },
    locale: 'cs-CZ',
    serviceWorkers: 'block',
    storageState: await context.storageState(),
  });
  const q = await x.newPage();
  try {
    await q.clock.install();
    await q.goto(network.url);
    await q.clock.resume();
    await typeCode(YOGURT, q);
    await q.locator('.advice').waitFor();
    for (let n = 0; n < 6; n++) {
      await q.clock.runFor(20000);
      await settled();
    }
    assert.match(await text('#screen', q), /Tuk se vejde/);
    network.rule('GET', /barcodes/, 'hold', 99);
    await q.clock.runFor(31000);
    await q.clock.runFor(31000);
    await settled();
    assert.ok(!NONE.test(await text('#screen', q)), await text('#screen', q));
  } finally {
    network.clear();
    await x.close();
  }
});

const limits = async (meal, whole) => {
  await go('/nastaveni');
  await page.locator('#limit-meal').fill(String(meal));
  await page.locator('#limit-day').fill(String(whole));
  await button('Uložit dietu').click();
  await page.getByText('Uloženo.').waitFor();
  await settled();
};
const askAnew = async (note, where = page) => {
  await go('/', where);
  return ask(note, { where });
};

await test('the limits were changed: no screen says the old verdict', async () => {
  await wipe();
  await fresh();
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit').click()]);
  await ch.setFiles(codePhoto(YOGURT, { module: (0.45 * 1200) / 95 }));
  await page.waitForURL(/#\/kod\//);
  const u = page.url().split('#')[1];
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde/));
  const d = await askAnew('abc');
  await until(async () => assert.match(await text(), /zbude 45 g/));
  await limits(3, 4);
  network.rule('GET', /barcodes/, 'slow', 9, 1200);
  await page.goto(network.url + '/#' + u);
  await page.locator('.advice').waitFor();
  const at = await text();
  assert.ok(!/Tuk se vejde|Opatrně/.test(at));
  network.clear();
  await until(async () => assert.match(await text('.advice'), /Radši ne/), 4000);
  await go('/');
  const day = await text();
  assert.ok(!/V pohodě/.test(day), day.slice(0, 300));
  await page.goto(network.url + '/#' + d);
  await until(async () => assert.ok(!/zbude 45 g|V pohodě/.test(await text())), 4000);
  await until(async () => assert.match(await text(), /Radši ne|nad limit|přes/i), 6000);
  await limits(15, 50);
  await page.goto(network.url + '/#' + u);
  await until(async () => assert.match(await text('.advice'), /Tuk se vejde/), 4000);
});

await test('the clock goes back by an hour: judged again within the usual time, and then it holds', async () => {
  const x = await browser.newContext({
    viewport: { width: 402, height: 874 },
    hasTouch: true,
    isMobile: true,
    locale: 'cs-CZ',
    serviceWorkers: 'block',
    storageState: await context.storageState(),
  });
  const q = await x.newPage();
  try {
    await q.clock.install();
    await q.goto(network.url);
    await q.locator('.left').waitFor();
    await q.clock.resume();
    await typeCode(YOGURT, q);
    const T1 = () => text('.advice', q);
    await until(async () => assert.match(await T1(), /Tuk se vejde/));
    await q.clock.setSystemTime(Date.now() - 3600_000);
    await q.clock.resume().catch(() => {});
    await until(async () => assert.match(await T1(), /Počítám/), 3000);
    const s = Date.now();
    await until(async () => assert.match(await T1(), /Tuk se vejde/), 40000);
    await sleep(3000);
    assert.match(await T1(), /Tuk se vejde/);
    await q.locator('#product-amount').fill('80');
    await until(async () => assert.match(await T1(), /Tuk se vejde/), 5000);
  } finally {
    await x.close();
  }
});

await end();
