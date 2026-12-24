// Leftovers for tomorrow and portions on a bad network.

import assert from 'node:assert/strict';

import { day, untilTrue } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const { page, network, test, end, api, entries, settled, button, reads } = await start({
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

const counts = async () => (await Promise.all([-2, -1, 1].map(async (d) => (await entries(d)).length))).join();

const tomorrow = async (name) => {
  await button('Zbylo na zítra').click();
  await page.locator('dialog').getByRole('button', { name, exact: true }).click();
};

await test('tomorrow: half, lost answers of the copy and of the portion', async () => {
  await mk();
  network.rule('POST', COPY, 'lose', 1);
  network.rule('PUT', ENTRY, 'lose', 1);
  await tomorrow('půlka porce');
  await reads(/Zapsáno na zítřek/, '.copied', 30000);
  const [x, ...more] = await entries(1);
  assert.equal(more.length, 0);
  assert.equal(x.portion, 0.5);
  assert.equal(x.totals.fat_high, 4.1);
  await button('Zbylo na zítra').click();
  await page.getByText('Na zítřek už to zapsané je.').waitFor();
  await page.reload();
  await reads(/Zapsáno na zítřek/, '.copied');
  await button('Vrátit').click();
  await untilTrue(async () => (await counts()) === '0,0,0');
});

await test('tomorrow: half is never the whole', async () => {
  await mk();
  network.rule('PUT', ENTRY, 'cut', 99);
  network.rule('POST', /^\/api\/entries$/, 'lose', 2);
  await tomorrow('půlka porce');
  await reads(/Zapsáno na zítřek/, '.copied', 30000);
  const x = await entries(1);
  assert.equal(x.length, 1);
  assert.equal(x[0].portion, 0.5);
  assert.equal(x[0].totals.fat_high, 4.1);
});

await test('portion: a lost answer, then the same tap', async () => {
  const e = await mk();
  network.rule('PUT', ENTRY, 'lose', 9);
  await button('půlka porce').click();
  await page
    .getByText(/Server neodpovídá|nedorazila/)
    .first()
    .waitFor();
  network.clear();
  await button('půlka porce')
    .click()
    .catch(() => {});
  await untilTrue(async () => (await button('půlka porce').getAttribute('aria-pressed')) === 'true');
  await settled();
  assert.equal(await page.getByText('mezitím změnil').count(), 0);
  assert.equal((await api('GET', '/entries/' + e.id)).totals.fat_high, 4.1);
});

await end();
