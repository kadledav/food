// A photo from the camera is written at once; a note and the way back come after.

import assert from 'node:assert/strict';
import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 2 });
const { page, network, test, end, api, entries, addEntry, settled, go, fresh, button, dialogButton, text, reads, choosePhoto, photo, online } = w;
const snack = () => addEntry(0, '12:20', 'lunch', 'Skyr s malinami', [item('skyr', 300, 200, 10, 30, 3, 3)]);
const top = () => page.locator('.day-top').evaluate((e) => e.getBoundingClientRect().height);
const shoot = async () => choosePhoto(await photo({ hue: 90 }), 'Vyfotit');
const analysed = () => until(async () => { const e = (await entries()).at(-1); assert.equal(e?.analysis?.state, 'done'); return e; }, 20000);
const noDialog = () => until(async () => assert.equal(await page.locator('dialog').count(), 0));
const paid = async () => (await api('GET', '/session')).analyses.spent;
const queued = () => page.evaluate(async () => { const q = await import('/js/queue.js'); return q.unsent('meal', 'note', 'takeback', 'correct').map(({ kind, state }) => `${kind} ${state}`); });

await test('a photo is written at once, nothing moves, then the values', async () => {
  await snack();
  await fresh();
  const before = await top();
  const heights = [];
  await page.exposeFunction('height', (x) => heights.push(x));
  await page.evaluate(() => new MutationObserver(() => window.height([document.querySelector('.day-top').getBoundingClientRect().height, document.querySelectorAll('.meals section').length, document.querySelectorAll('.meals li').length])).observe(document.querySelector('.day'), { childList: true, subtree: true }));
  await shoot();
  await reads(/Zapsáno, počítá se \| Přidat poznámku \| Vrátit/);
  assert.equal(await page.locator('dialog').count(), 0);
  await reads(/jedno jídlo se ještě počítá/, '.left-counting');
  assert.equal(await top(), before);
  assert.doesNotMatch(await text(), /Čeká na odeslání/);
  assert.ok(heights.every(([h, sections]) => h === before && sections === 1), JSON.stringify(heights));
  const e = await analysed();
  assert.equal(e.analysis.note, null || '');
  await until(async () => assert.doesNotMatch(await text(), /počítá se/));
  assert.match(await text('.meals'), /Přidat poznámku \| Vrátit/);
  await button('Vrátit').click();
  await until(async () => assert.equal((await entries()).length, 1));
  assert.doesNotMatch(await text('.meals'), /Vrátit/);
  // Later it is a row as any other.
});

await test('two photos one after another: the button has its name back', async () => {
  await fresh();
  await page.evaluate(() => {
    const { toBlob } = HTMLCanvasElement.prototype;
    let ms = 3000;
    HTMLCanvasElement.prototype.toBlob = function late(...how) { setTimeout(() => toBlob.apply(this, how), ms); ms += 500; };
  });
  await shoot();
  await button('Zapisuju…').waitFor();
  await choosePhoto(await photo({ hue: 200 }), 'Zapisuju…');
  await untilTrue(async () => (await entries()).length === 2, 30000);
  await button('Vyfotit').waitFor({ timeout: 10000 });
  assert.equal(await button('Zapisuju…').count(), 0);
});

await test('a note while the phone has no signal goes with the photo', async () => {
  await fresh();
  network.down = true;
  await shoot();
  await reads(/Zapsáno v telefonu/);
  await button('Přidat poznámku').click();
  await page.locator('#later-note').fill('jen půlka, bez omáčky');
  await dialogButton('Uložit').click();
  await noDialog();
  await reads(/jen půlka, bez omáčky/);
  // A closed page keeps it.
  await page.reload();
  await reads(/jen půlka, bez omáčky/);
  network.down = false;
  network.seen = [];
  await page.reload();
  const e = await analysed();
  assert.equal(e.analysis.note, 'jen půlka, bez omáčky');
  assert.equal(e.analysis.correction, null);
  assert.equal((await entries()).length, 1);
  assert.ok(!network.seen.some((x) => /\/note|\/analyse$/.test(x) && !/entries\/analyse/.test(x)), String(network.seen));
});

await test('a note while the photo is being sent', async () => {
  await fresh();
  const rule = network.rule('POST', /entries\/analyse/, 'slow', 1, 2500);
  await shoot();
  await reads(/Zapsáno, počítá se/);
  await untilTrue(async () => rule.hits === 1);
  await button('Přidat poznámku').click();
  await page.locator('#later-note').fill('s máslem');
  await dialogButton('Uložit').click();
  await reads(/s máslem/);
  const e = await until(async () => { const x = (await entries())[0]; assert.ok([x.analysis.note, x.analysis.correction].includes('s máslem')); assert.equal(x.analysis.state, 'done'); return x; }, 20000);
  assert.equal((await entries()).length, 1);
  await until(async () => assert.deepEqual(await queued(), []));
  assert.ok(e.items.length > 0);
});

await test('a note while the model works starts a new analysis when it ends', async () => {
  await fresh();
  await shoot();
  await until(async () => assert.equal((await entries())[0]?.analysis.state, 'running'));
  await button('Přidat poznámku').click();
  await page.locator('#later-note').fill('snědl jsem půl');
  await dialogButton('Uložit').click();
  await reads(/snědl jsem půl/);
  await until(async () => { const x = (await entries())[0]; assert.equal(x.analysis.note, 'snědl jsem půl'); assert.equal(x.analysis.state, 'done'); }, 20000);
  await until(async () => assert.deepEqual(await queued(), []));
  await settled();
  // Also when it is done already.
  await button(/poznámku/).click();
  await page.locator('#later-note').fill('bez omáčky');
  await dialogButton('Uložit').click();
  await until(async () => { const x = (await entries())[0]; assert.equal(x.analysis.note, 'bez omáčky'); assert.equal(x.analysis.state, 'done'); }, 20000);
});

await test('a note with lost answers is added once', async () => {
  await fresh();
  await shoot();
  const e = await analysed();
  await settled();
  const before = await paid();
  const lost = network.rule('POST', /entries\/\d+\/note/, 'lose', 1);
  await button('Přidat poznámku').click();
  await page.locator('#later-note').fill('na másle');
  await dialogButton('Uložit').click();
  await until(async () => { const x = (await entries())[0]; assert.equal(x.analysis.note, 'na másle'); assert.equal(x.analysis.state, 'done'); }, 20000);
  await until(async () => assert.deepEqual(await queued(), []), 20000);
  assert.equal(lost.hits, 1);
  assert.equal(await paid(), before + 1);
  assert.equal((await entries())[0].id, e.id);
});

await test('undo in every state', async () => {
  // Waiting in the phone, never sent.
  await fresh();
  network.down = true;
  await shoot();
  await reads(/Zapsáno v telefonu/);
  await page.context().setOffline(true);
  await button('Vrátit').first().click();
  await until(async () => assert.doesNotMatch(await text('.meals'), /Zapsáno/));
  await page.context().setOffline(false);
  network.down = false;
  await online();
  await sleep(500);
  assert.equal((await entries()).length, 0);
  // While it is being sent.
  await fresh();
  const rule = network.rule('POST', /entries\/analyse/, 'slow', 1, 2000);
  await shoot();
  await untilTrue(async () => rule.hits === 1);
  await button('Vrátit').first().click();
  await sleep(2600);
  await until(async () => assert.equal((await entries()).length, 0));
  await until(async () => assert.deepEqual(await queued(), []));
  // During the analysis.
  await fresh();
  await shoot();
  await until(async () => assert.equal((await entries())[0]?.analysis.state, 'running'));
  await button('Vrátit').first().click();
  await until(async () => assert.equal((await entries()).length, 0));
  await reads(/Dnes ještě nic zapsaného/);
  // Without a signal, then the page is closed.
  await shoot();
  await until(async () => assert.equal((await entries())[0]?.analysis.state, 'running'));
  await settled();
  network.down = true;
  await button('Vrátit').first().click();
  await reads(/Smaže se, až bude signál/);
  await page.goto('about:blank');
  network.down = false;
  await fresh();
  await until(async () => assert.equal((await entries()).length, 0));
});

await test('a photo thrown away in the phone can be brought back', async () => {
  await fresh();
  await page.context().setOffline(true);
  await page.evaluate(() => { Object.defineProperty(navigator, 'onLine', { configurable: true, get: () => false }); });
  await shoot();
  await reads(/Zapsáno v telefonu/);
  await button('Vrátit').click();
  await reads(/Zahozeno/, '.just-written');
  await page.locator('.just-written').getByRole('button', { name: /Vrátit/ }).click();
  await reads(/Zapsáno v telefonu/, '.meals');
  await page.context().setOffline(false);
  await page.evaluate(() => { delete navigator.onLine; });
  await online();
  await analysed();
  assert.equal((await entries()).length, 1);
});

await test('the gallery and another day keep the form, so does a file that is no photo', async () => {
  await fresh();
  await w.pickPhoto(await photo());
  await page.locator('.capture-photo img').waitFor();
  await button('Zrušit').click();
  await dialogButton('Zahodit').click();
  await noDialog();
  await choosePhoto({ name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.from('nic') }, 'Vyfotit');
  await reads(/nedá otevřít/, 'dialog');
  await button('Zrušit').click();
  await noDialog();
  await go('/day/' + day(-1));
  await shoot();
  await page.locator('.capture-photo img').waitFor();
  assert.equal((await entries()).length, 0);
});

await end();
