// What gets through to the server while a finger is on the screen: the tap does
// what stood under it, and the screen is drawn anew once, after it.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const w = await start({ analysisDelay: 1, beforeEach: 'startOver' });
const { page, network, test, end, api, entries, addEntry, go, openEntry, openWords, button, dialogButton, noDialog, formButton, link, reads, settled, ask, onAnotherPhone } = w;

const SCHNITZEL = item('smažený řízek', 200, 480, 38, 24, 22, 27, 2);
const SALAD = item('bramborový salát', 187, 260, 5, 30, 12, 15, 3);
const overview = () => link('Přehled').first();
const meal = () => page.locator('.meals a[href*="entries"]').first();

/** Lunch opened at `where`: 'entry', or 'day'. */
const lunch = async (where) => {
  const { id } = await addEntry(0, '00:02', 'lunch', 'Řízek se salátem', [SCHNITZEL, SALAD]);
  await openEntry(id);
  if (where === 'day') await go('/');
  return id;
};
/** Another amount of the schnitzel, as from its sheet; it is on its way until `isThrough`. */
const change = async (id, grams, ms = 900) => {
  const rule = network.rule('PUT', new RegExp(`/entries/${id}$`), 'slow', 1, ms);
  await page.evaluate(async ([entry, wanted]) => {
    const [{ setGrams }, { knownEntry }] = await Promise.all([import('/js/weighed.js'), import('/js/diary.js')]);
    setGrams(knownEntry(entry), 0, wanted);
  }, [id, grams]);
  await until(() => assert.equal(rule.hits, 1));
  // What the phone draws by itself is drawn before the finger comes.
  await sleep(100);
};
const isThrough = (kind = 'amount') => until(async () => assert.equal(await page.evaluate(async (one) => (await import('/js/queue.js')).unsent(one).length, kind), 0));

const press = async (locator) => {
  await locator.scrollIntoViewIfNeeded();
  await locator.hover();
  await page.mouse.down();
};
/** How many times was the place drawn anew since; one drawing is one, whatever it changes. */
const countDrawings = (selector) => page.evaluate((where) => {
  globalThis.drawings = 0;
  new MutationObserver(() => { globalThis.drawings += 1; }).observe(document.querySelector(where), { childList: true });
}, selector);
const drawings = () => page.evaluate(() => globalThis.drawings);
/** A finger that comes, or goes, without a click. */
const pointer = (type, pointerId = 0) => page.evaluate(([one, id]) => { document.querySelector('h1').dispatchEvent(new PointerEvent(one, { bubbles: true, isPrimary: true, pointerId: id })); }, [type, pointerId]);

for (const [name, where, target, opens] of [
  ['the overview from the day', 'day', overview, () => page.waitForURL(/#\/overview/)],
  ['a meal from the day', 'day', meal, () => page.waitForURL(/#\/entries\//)],
  ['"Opravit" of a meal', 'entry', () => button('Opravit', { exact: true }), () => link('Upravit složení').waitFor()],
  ['a food of a meal', 'entry', () => button(/^bramborový salát /), () => page.getByRole('slider', { name: 'Množství' }).waitFor()],
]) await test(`${name} opens although a change gets through under the finger`, async () => {
  const id = await lunch(where);
  await change(id, 150);
  await press(target());
  await isThrough();
  await sleep(200);
  await page.mouse.up();
  await opens();
  if (where === 'entry') {
    // What came is under the sheet, and that stays with its focus.
    await reads(/řízek[^|]*\| [^|]*150/);
    await settled();
    assert.equal(await page.locator('dialog[open]').count(), 1);
    assert.equal(await page.evaluate(() => document.querySelector('dialog').contains(document.activeElement)), true);
  }
});

await test('the screen is drawn once, when the finger is gone', async () => {
  const id = await lunch('day');
  await change(id, 150);
  const before = await meal().innerText();
  await countDrawings('.meals');
  await press(page.locator('h1').first());
  await isThrough();
  await sleep(400);
  assert.equal(await drawings(), 0, 'under the finger');
  assert.equal(await meal().innerText(), before);
  await page.mouse.up();
  await until(async () => assert.notEqual(await meal().innerText(), before));
  await settled();
  assert.equal(await drawings(), 1);
});

await test('a finger whose end nobody tells holds the screen for three seconds at most', async () => {
  const id = await lunch('day');
  await change(id, 150, 300);
  const before = await meal().innerText();
  const from = Date.now();
  await pointer('pointerdown');
  await isThrough();
  // Other fingers do not make it longer.
  const more = setInterval(() => pointer('pointerdown').catch(() => {}), 700);
  try {
    await until(async () => assert.notEqual(await meal().innerText(), before), 6000);
  } finally {
    clearInterval(more);
  }
  const took = Date.now() - from;
  assert(took > 2000 && took < 4500, `${took} ms`);
});

await test('of two fingers the last one decides', async () => {
  const id = await lunch('day');
  await change(id, 150);
  await pointer('pointerdown', 11);
  await pointer('pointerdown', 12);
  await isThrough();
  await countDrawings('.meals');
  await pointer('pointerup', 11);
  await sleep(700);
  assert.equal(await drawings(), 0);
  await pointer('pointerup', 12);
  await until(async () => assert.equal(await drawings(), 1));
});

await test('who scrolls, taps by the keyboard or by a screen reader waits for nothing', async () => {
  const id = await lunch('day');
  await change(id, 150);
  const before = await meal().innerText();
  await pointer('pointerdown');
  await isThrough();
  assert.equal(await meal().innerText(), before);
  // The browser has taken it for scrolling.
  await pointer('pointercancel');
  await until(async () => assert.notEqual(await meal().innerText(), before), 600);

  // Without any finger it comes at once, and the focus stays where it was.
  await openEntry(id);
  await change(id, 100);
  const mend = button('Opravit', { exact: true });
  await mend.focus();
  await countDrawings('.bar');
  await isThrough();
  await until(async () => assert((await drawings()) > 0), 600);
  assert.equal(await mend.evaluate((one) => one === document.activeElement), true);
  await page.keyboard.press('Enter');
  await link('Upravit složení').waitFor();
  await dialogButton('Zrušit').click();
  await noDialog();

  // A screen reader clicks, and no pointer comes before it.
  await change(id, 50);
  await isThrough();
  await mend.evaluate((one) => one.click());
  await link('Upravit složení').waitFor();
});

await test('a long press is no tap, and the screen goes on after it', async () => {
  const id = await lunch('day');
  await change(id, 150);
  const before = await meal().innerText();
  await press(page.locator('h1').first());
  await isThrough();
  await sleep(1200);
  assert.equal(await meal().innerText(), before);
  await page.mouse.up();
  await until(async () => assert.notEqual(await meal().innerText(), before), 1000);
});

await test('"Vrátit" takes back also what gets to the server under the finger', async () => {
  const sending = network.rule('POST', /\/entries\/analyse/, 'slow', 1, 1500);
  await openWords('Nové jídlo', 'guláš');
  await formButton('Zapsat').click();
  const undo = page.locator('.counting').getByRole('button', { name: 'Vrátit' });
  await undo.waitFor();
  await until(() => assert.equal(sending.hits, 1));
  await press(undo);
  await until(async () => assert.equal((await entries()).length, 1));
  await isThrough('meal');
  await page.mouse.up();
  await reads(/Smazáno \| [^|]* \| Vrátit/, '.meals');
  await until(async () => assert.equal((await entries()).length, 0), 20_000);
});

await test('"Vrátit" of a dish that was written under the finger', async () => {
  await ask('polévka');
  const writing = network.rule('POST', /\/queries\/\d+\//, 'slow', 1, 1500);
  await button('Dám si tohle').first().click();
  await dialogButton('celá porce').click();
  const undo = button('Vrátit').first();
  await undo.waitFor();
  await until(() => assert.equal(writing.hits, 1));
  await press(undo);
  await isThrough('dish');
  await page.mouse.up();
  await button('Dám si tohle').first().waitFor();
  await until(async () => assert.equal((await entries()).length, 0));
});

await test('midnight waits for the finger, and does not bring back the day that was left', async () => {
  await onAnotherPhone({}, async (q) => {
    const heading = q.getByRole('heading', { name: /Dnes/ }).first();
    await heading.waitFor();
    const older = q.getByRole('link', { name: 'Přehled' }).first();
    await settled(q);
    await older.hover();
    await q.mouse.down();
    await older.evaluate((one) => { globalThis.pressed = one; });
    // The day is looked at every five seconds.
    await q.clock.setFixedTime(new Date(`${day(1)}T00:00:05`));
    await sleep(100);
    await q.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await sleep(500);
    assert.equal(await q.evaluate(() => globalThis.pressed.isConnected), true);
    await q.mouse.up();
    await q.waitForURL(/#\/overview/);
    await settled(q);
    assert.match(q.url(), /#\/overview/);
  }, (q) => q.clock.install({ time: new Date().setHours(23, 59, 40, 0) }));
});

await test('midnight does not close the sheet that the tap has opened', async () => {
  await onAnotherPhone({}, async (q) => {
    await settled(q);
    const date = q.locator('.day-title small');
    const before = await date.innerText();
    await button('Jinak', {}, q).hover();
    await q.mouse.down();
    await q.clock.setFixedTime(new Date(`${day(1)}T00:00:05`));
    await q.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await sleep(300);
    await q.mouse.up();
    await sleep(1500);
    const sheet = q.locator('dialog[open]');
    assert.equal(await sheet.count(), 1);
    await q.keyboard.press('Escape');
    await until(async () => assert.equal(await sheet.count(), 0));
    // The new day comes once it is closed.
    await q.clock.runFor(1500);
    await until(async () => assert.notEqual(await date.innerText(), before));
  }, (q) => q.clock.install({ time: new Date().setHours(23, 59, 40, 0) }));
});

await end();
