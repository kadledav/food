// Copies of a meal to other days on a bad network: each once, and undone for good.

import assert from 'node:assert/strict';

import { day, sleep, untilTrue } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const { page, network, test, end, api, entries, settled, fresh, button, text, reads } = await start({
  serviceWorkers: 'allow',
  beforeEach: 'startOver',
});

const EAT = /\/eat$/;
const ENTRY = /^\/api\/entries\/\d+/;
const COPY = /^\/api\/entries\/\d+\/copy$/;
const ENTRIES = /^\/api\/entries$/;

const openEntry = async (id) => {
  await page.goto(network.url + '/#/x');
  await page.goto(network.url + `/#/zaznam/${day()}/${id}`);
  await page.getByRole('heading', { name: 'Příště bez focení' }).waitFor();
};

const mk = async () => {
  const e = await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: '12:10',
    meal: 'lunch',
    title: 'Kuře s rýží',
    flags: ['fried'],
    items: [item('kuře', 150, 200, 40, 0, 3.3, 6.1), item('rýže', 180, 235, 5, 50, 1, 2)],
  });
  await openEntry(e.id);
  return e;
};

const pickDays = async (...ds) => {
  await button('Na jiné dny').click();
  await page.locator('dialog .calendar').waitFor();
  for (const d of ds) {
    const b = page
      .locator('dialog .calendar button:not([disabled])')
      .filter({ hasText: new RegExp('^' + Number(day(d).slice(8)) + '\\.?$') })
      .last();
    await b.click();
  }
  await page.locator('dialog').getByRole('button', { name: 'Zapsat', exact: true }).click();
  await page.locator('dialog').waitFor({ state: 'detached' });
};

const counts = async () => (await Promise.all([-2, -1, 1].map(async (d) => (await entries(d)).length))).join();

const copied = () => text('.copied');

await test('copies: three days, once each, said and undone', async () => {
  await mk();
  await pickDays(-2, -1);
  await reads(/Zapsáno na 2 dny/, '.copied');
  assert.equal(await counts(), '1,1,0');
  await button('Vrátit').click();
  await untilTrue(async () => (await counts()) === '0,0,0');
  assert.equal(await page.locator('.copied').count(), 0);
});

await test('copies: lost answers, each day once', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 3);
  await pickDays(-2, -1);
  await reads(/Zapsáno na 2 dny/, '.copied', 30000);
  assert.equal(await counts(), '1,1,0');
});

await test('copies: lost, reload, the same days cannot be chosen again', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 1);
  network.rule('GET', /session/, 'cut', 1);
  network.rule('POST', COPY, 'cut', 1);
  await pickDays(-2, -1);
  await settled();
  await page.reload();
  await page.locator('.copied').waitFor();
  await button('Na jiné dny').click();
  const n = await page.locator('dialog .calendar button[aria-pressed=true][disabled]').count();
  assert.equal(n, 2);
  await page.keyboard.press('Escape');
  await reads(/Zapsáno na 2 dny/, '.copied', 30000);
  assert.equal(await counts(), '1,1,0');
  await page.reload();
  await reads(/Zapsáno na 2 dny/, '.copied');
  await button('Vrátit').click();
  await untilTrue(async () => (await counts()) === '0,0,0');
});

await test('copies: undo while the answer is lost', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 1);
  network.rule('GET', /session/, 'cut', 9);
  network.rule('POST', COPY, 'cut', 99);
  await pickDays(-2, -1);
  await untilTrue(async () => (await counts()).includes('1'));
  await settled();
  await button('Vrátit').click();
  await settled();
  network.clear();
  await untilTrue(async () => (await counts()) === '0,0,0', 40000);
  await sleep(3000);
  assert.equal(await counts(), '0,0,0');
});

await test('copies: undo while it is on its way', async () => {
  await mk();
  network.rule('POST', COPY, 'late', 1, 2000);
  await pickDays(-1);
  await button('Vrátit').click();
  await sleep(4000);
  assert.equal(await counts(), '0,0,0');
});

await test('copies: offline, reload, then once', async () => {
  const e = await mk();
  network.down = true;
  await pickDays(-2, -1);
  await reads(/Zapíše se na 2 dny/, '.copied');
  await sleep(3500);
  await page.reload();
  await page.locator('.copied').waitFor();
  network.down = false;
  await reads(/Zapsáno na 2 dny/, '.copied', 45000);
  assert.equal(await counts(), '1,1,0');
});

await test('copies: refused one is said, with another try', async () => {
  const e = await mk();
  network.down = true;
  await pickDays(-1);
  await settled();
  await api('PUT', '/entries/' + e.id, {
    revision: e.revision,
    date: e.date,
    time: e.time,
    meal: e.meal,
    title: e.title,
    flags: e.flags,
    items: e.items,
  });
  network.down = false;
  await reads(/Zapsáno na včerejšek/, '.copied', 45000);
});

await test('copies: a copy deleted elsewhere can be written again', async () => {
  const e = await mk();
  await pickDays(-1);
  await reads(/Zapsáno na včerejšek/, '.copied');
  await api('DELETE', '/entries/' + (await entries(-1))[0].id);
  await fresh();
  await openEntry(e.id);
  await settled();
  assert.equal(await page.locator('.copied').count(), 0);
  await pickDays(-1);
  await reads(/Zapsáno na včerejšek/, '.copied');
  assert.equal(await counts(), '0,1,0');
});

await test('copies: another day added on the second try', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 9);
  await pickDays(-1);
  await settled();
  await pickDays(-2, 1);
  network.clear();
  await reads(/Zapsáno na 3 dny/, '.copied', 40000);
  assert.equal(await counts(), '1,1,1');
});

await end();
