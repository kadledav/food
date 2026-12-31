// What is typed right before the app goes away, and a storage of the phone that is full or hangs.

import assert from 'node:assert/strict';

import { sleep, until } from '../lib/time.mjs';
import { BISCUITS, start } from '../lib/world.mjs';

const {
  page,
  network,
  test,
  end,
  entries,
  settled,
  go,
  fresh,
  startOver,
  button,
  link,
  dialogButton,
  text,
  online,
  typeCode,
  takePhoto,
  formButton,
} = await start({ beforeEach: 'startOver' });

// The database that does not answer any more, as Safari does it.
await page.addInitScript(() => {
  const { open } = IDBFactory.prototype;
  IDBFactory.prototype.open = function (...given) {
    return window.__stall ? {} : open.apply(this, given);
  };
});
const rec = () => page.evaluate(() => localStorage.getItem('food.leaving'));
const saved = () =>
  until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });

await test('what is typed right before the app goes away stays', async () => {
  const n0 = 'Paštika';
  for (const [how, leave] of [
    ['reload', () => page.reload()],
    ['away', () => page.goto('about:blank')],
  ]) {
    await fresh();
    await typeCode('8590000009995');
    await link('Opsat z obalu').click();
    await page.getByLabel('Název').waitFor();
    await settled();
    await page.getByLabel('Název').fill(n0 + how);
    await page.getByLabel('Tuky (g)').fill('24');
    await leave();
    await fresh();
    await page.locator('.meals .meal', { hasText: '009995' }).first().click();
    await page.getByLabel('Název').waitFor();
    assert.equal(await page.getByLabel('Název').inputValue(), n0 + how);
    assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '24');
    await link('Zpět').click();
    await dialogButton('Odejít').click();
    await link('Opsat z obalu').waitFor();
    await page.evaluate(async () => {
      const s = await import('/js/scans.js');
      for (const j of s.scans()) await s.forgetScan(j);
    });
  }
  for (const [how, leave] of [
    ['reload', () => page.reload()],
    ['away', () => page.goto('about:blank')],
  ]) {
    await fresh();
    await button('Jinak').click();
    await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
    await page.locator('#note').fill('rohlík ' + how);
    await leave();
    await fresh();
    await page.locator('#note').waitFor();
    assert.equal(await page.locator('#note').inputValue(), 'rohlík ' + how);
    await formButton('Zrušit').click();
    await dialogButton('Zahodit').click();
    await settled();
  }
});

await test('what was kept while leaving never comes back once it is stored, sent or thrown away', async () => {
  const rec = () => page.evaluate(() => localStorage.getItem('food.leaving'));
  const away = (v) =>
    page.evaluate((v) => {
      dispatchEvent(new Event(v ? 'pagehide' : 'pageshow'));
    }, v);
  await fresh();
  await button('Jinak').click();
  await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
  await page.locator('#note').fill('duch');
  await sleep(900);
  await page.locator('#note').fill('duch jede');
  await away(true);
  assert.match((await rec()) ?? 'stored', /duch jede|stored/);
  await until(async () => assert.equal(await rec(), null));
  await away(false);
  await formButton('Zrušit').click();
  await dialogButton('Zahodit').click();
  await settled();
  await fresh();
  await settled();
  assert.equal(await page.locator('#note').count(), 0);
  const left = await page.evaluate(async () => {
    const d = await import('/js/device.js');
    const job = { key: 'k1', kind: 'meal', state: 'draft', note: 'x', small: null, large: null };
    d.storeLeaving(job);
    d.storeLeaving({ ...job, key: 'k2' });
    d.forgetOthers();
    const a = localStorage.getItem('food.leaving');
    await d.forgetJob('k1');
    const b = JSON.parse(localStorage.getItem('food.leaving')).map((j) => j.key);
    const back = (await d.withLeft([])).map((j) => j.key);
    const e = localStorage.getItem('food.leaving');
    await d.forgetJob('k2');
    return { kept: a !== null, b, back, e };
  });
  assert.deepEqual(left, { kept: true, b: ['k2'], back: ['k2'], e: null });
});

const set = (v) =>
  page.evaluate((v) => {
    window.__stall = v;
  }, v);

const fire = (n) =>
  page.evaluate((n) => {
    dispatchEvent(new Event(n));
  }, n);

await test('the store hangs while leaving, the page lives on, the meal is confirmed: it stays confirmed', async () => {
  await button('Jinak').click();
  await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
  await page.locator('#note').fill('večeře');
  await sleep(1200);
  await set(true);
  await page.locator('#note').fill('večeře a čaj');
  await fire('pagehide');
  await until(async () => assert.match(await rec(), /večeře a čaj/));
  await sleep(3400);
  await fire('pageshow');
  await set(false);
  network.down = true;
  await formButton('Zapsat').click();
  await until(async () => assert.match(await text('.day'), /večeře a čaj/));
  assert.equal(await rec(), null);
  await page.reload();
  await page.locator('.day').waitFor();
  await until(async () => assert.match(await text('.day'), /večeře a čaj/));
  await settled();
  assert.equal(await page.locator('#note').count(), 0);
  network.down = false;
  await online();
  await saved();
  await fresh();
  await settled();
  assert.equal(await page.locator('#note').count(), 0);
  assert.equal((await entries()).length, 1);
});

await test('what is just being stored when the app goes away stays too', async () => {
  await takePhoto();
  // The photo itself is stored before the store gets slow.
  await until(async () => {
    const stored = await page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).length);
    assert.equal(stored, 1);
  });
  await set(true);
  await page.locator('#note').fill('jen půlka');
  // The form has begun to store it.
  await sleep(600);
  await page.reload();
  await page.locator('.capture-photo img').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 'jen půlka');
  await settled();
  assert.equal(await rec(), null);
});

await test('what is just being thrown away does not come back', async () => {
  await set(true);
  await page.evaluate(async () => {
    const { dropDraft, keepDraft } = await import('/js/queue.js');
    // It resolves when the store is given up, so the draft was never stored.
    const draft = await keepDraft({ kind: 'meal', note: 'zahozené', moment: {}, small: null, large: null });
    dropDraft(draft);
  });
  await page.reload();
  await page.locator('.left').waitFor();
  await settled();
  assert.equal(await rec(), null);
  assert.equal(await page.locator('#note').count(), 0);
});

await test('whatever happens later forgets the copy at once, also with a dead database', async () => {
  network.down = true;
  const r = await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    const rec = () => JSON.parse(localStorage.getItem('food.leaving') ?? '[]').map((j) => j.note);
    const out = {};
    const moment = { date: '2026-01-02', time: '12:00', meal: 'lunch' };
    const leave = async (note) => {
      let d = await q.keepDraft({ kind: 'meal', note: 'old', moment, small: null, large: null });
      window.__stall = true;
      dispatchEvent(new Event('pagehide'));
      const p = q.keepDraft({ note }, d);
      await new Promise((r) => setTimeout(r, 30));
      const had = rec();
      dispatchEvent(new Event('pageshow'));
      return { d, had, p };
    };
    for (const [n, act] of [
      ['typed', (d) => q.keepDraft({ note: 'newer' }, d)],
      ['sent', (d) => q.send({ kind: 'meal', note: 'x', moment }, d)],
      ['dropped', (d) => q.dropDraft(d)],
    ]) {
      const { d, had } = await leave(n);
      const done = act(d);
      await new Promise((r) => setTimeout(r, 30));
      out[n] = [had, rec()];
      await done;
      window.__stall = false;
      await q.discard(d.key);
      await q.dropDraft(d);
    }
    return out;
  });
  assert.deepEqual(r, { typed: [['typed'], []], sent: [['sent'], []], dropped: [['dropped'], []] });
  network.down = false;
});

await test('at the start a copy never wins over a newer job or one in another state', async () => {
  const r = await page.evaluate(async () => {
    const d = await import('/js/device.js');
    const out = {};
    const base = { key: 't1', kind: 'meal', small: null, large: null };
    for (const [n, before, copy] of [
      ['older draft', { state: 'draft', turn: 2, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['no turn yet', { state: 'draft', note: 'db' }, { state: 'draft', turn: 1, note: 'copy' }],
      ['same', { state: 'draft', turn: 3, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['newer draft', { state: 'draft', turn: 4, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['waiting', { state: 'waiting', turn: 2, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['refused', { state: 'refused', turn: 2, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['answered', { state: 'answered', turn: 2, note: 'db' }, { state: 'draft', turn: 3, note: 'copy' }],
      ['never stored', null, { state: 'draft', turn: 1, note: 'copy' }],
    ]) {
      d.storeLeaving({ ...base, ...copy });
      const l = await d.withLeft(before ? [{ ...base, ...before }] : []);
      out[n] = [l.map((j) => j.note + ' ' + j.state).join(), localStorage.getItem('food.leaving')];
      await d.forgetJob('t1');
    }
    return out;
  });
  assert.deepEqual(r, {
    'older draft': ['copy draft', null],
    'no turn yet': ['copy draft', null],
    same: ['db draft', null],
    'newer draft': ['db draft', null],
    waiting: ['db waiting', null],
    refused: ['db refused', null],
    answered: ['db answered', null],
    'never stored': ['copy draft', null],
  });
});

await test('a full phone: not said to be stored, and what helps', async () => {
  await go('/');
  await page.evaluate(() => {
    window.__put = IDBObjectStore.prototype.put;
    IDBObjectStore.prototype.put = () => {
      throw new DOMException('full', 'QuotaExceededError');
    };
  });
  network.down = true;
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill(BISCUITS);
  await button('Najít').click();
  await until(async () => assert.match(await text('.product'), /Čeká na signál/));
  const x = await text('.product');
  assert.ok(!/uložený|zavřít/.test(x));
  assert.match(x, /nemá místo/);
  await link('zapiš hned ručně').click();
  await until(async () => assert.match(page.url(), /new-entry/));
  network.down = false;
  await page.evaluate(() => {
    IDBObjectStore.prototype.put = window.__put;
  });
  await startOver();
  network.down = true;
  await go('/').catch(() => {});
  network.down = false;
  await fresh();
  network.down = true;
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill(BISCUITS);
  await button('Najít').click();
  await until(async () => assert.match(await text('.product'), /Kód je uložený/));
  network.down = false;
});

await end();
