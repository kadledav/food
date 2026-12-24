// A dish eaten on a bad network: written once, undone for good.

import assert from 'node:assert/strict';

import { day, sleep, untilTrue } from '../lib/time.mjs';
import { start, newKey } from '../lib/world.mjs';

const { page, network, test, end, api, entries, questions, settled, fresh, button, reads, ask, eat, backToDay } = await start({
  serviceWorkers: 'allow',
  analysisDelay: 0.2,
  beforeEach: 'startOver',
});

const EAT = /\/eat$/;
const ENTRY = /^\/api\/entries\/\d+/;
const COPY = /^\/api\/entries\/\d+\/copy$/;
const ENTRIES = /^\/api\/entries$/;
const KEYS = /^\/api\/keys\//;

await test('half a dish is one request, also when the answers are lost', async () => {
  await ask('abc');
  network.seen = [];
  network.rule('POST', EAT, 'lose', 2);
  await eat('půlka porce');
  await page.getByText('Zapsáno dnes').waitFor({ timeout: 40000 });
  const e = await entries();
  assert.equal(e.length, 1);
  assert(Math.abs(e[0].portion - 0.5) < 0.01);
  assert.equal(network.seen.filter((x) => x.startsWith('PUT')).length, 0);
  assert.equal(network.seen.filter((x) => EAT.test(x)).length, 3);
});

await test('undo after a lost answer, still without signal: nothing stays', async () => {
  await ask('abc');
  network.rule('POST', EAT, 'lose', 1);
  network.rule('GET', /\/api\/session/, 'cut', 99);
  network.rule('POST', EAT, 'cut', 99);
  network.rule('DELETE', KEYS, 'cut', 2);
  await eat('celá porce');
  await reads(/až bude signál/);
  assert.equal((await entries()).length, 1);
  await button('Vrátit').click();
  await reads(/zatím neví/);
  await backToDay();
  await reads(/Smaže se, až bude signál/);
  await untilTrue(async () => (await entries()).length === 0, 20000);
  network.clear();
  await fresh();
  await settled();
  assert.equal((await entries()).length, 0);
  assert.equal(await page.locator('.meal').count(), 0);
});

await test('undo while the request is on its way: late arrival writes nothing', async () => {
  await ask('abc');
  network.rule('POST', EAT, 'late', 1, 2500);
  await eat('celá porce');
  await settled();
  await button('Vrátit').click();
  await button('Dám si tohle').waitFor();
  await sleep(3500);
  assert.equal((await entries()).length, 0);
  await eat('dvě porce');
  await page.getByText('Zapsáno dnes').waitFor();
  const e = await entries();
  assert.equal(e.length, 1);
  assert.equal(e[0].portion, 2);
});

await test('delete a confirmed one with a lost answer, reload: does not come back', async () => {
  await ask('abc');
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  network.rule('DELETE', ENTRY, 'lose', 1);
  await button('Vrátit').click();
  await settled();
  await page.reload();
  await button('Dám si tohle').waitFor({ timeout: 30000 });
  assert.equal((await entries()).length, 0);
  await sleep(4000);
  assert.equal((await entries()).length, 0);
});

await test('a stalled deletion can be tried again', async () => {
  await ask('abc');
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  network.rule('DELETE', ENTRY, 'hold', 1);
  await button('Vrátit').click();
  await button('Zkusit znovu').click({ timeout: 12500 });
  await button('Dám si tohle').waitFor({ timeout: 4000 });
  assert.equal((await entries()).length, 0);
});

await test('question deleted elsewhere after a lost answer: one entry, a half', async () => {
  await ask('abc');
  const id = (await questions())[0].id;
  network.rule('POST', EAT, 'lose', 1);
  network.rule('GET', /\/api\/session/, 'cut', 3);
  await eat('půlka porce');
  await untilTrue(async () => (await entries()).length === 1);
  await api('DELETE', '/queries/' + id);
  await untilTrue(
    async () => network.seen.includes('POST /api/entries') || network.seen.filter((x) => EAT.test(x)).length > 1,
    20000,
  );
  await sleep(1500);
  const e = await entries();
  assert.equal(e.length, 1);
  assert(Math.abs(e[0].portion - 0.5) < 0.01);
  await fresh();
  await settled();
  assert.equal(await page.locator('.meal').count(), 1);
});

await test('another phone wrote another portion', async () => {
  await ask('abc');
  const q = (await questions())[0];
  network.rule('GET', /^\/api\/queries\//, 'cut', 9);
  await api('POST', `/queries/${q.id}/dishes/0/eat`, {
    key: newKey(),
    revision: q.revision,
    portion: 0.5,
    date: day(),
    time: '12:00',
  }).catch(async (e) => {
    throw e;
  });
  await eat('dvě porce');
  await page.locator('#notice').getByText('z jiného telefonu').waitFor();
  network.clear();
  await page.reload();
  await reads(/půlka porce/);
  assert.equal((await entries()).length, 1);
});

await end();
