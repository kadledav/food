// A note for a meal that has its values: a new estimate from the photo and the
// note, or a correction of what the person has changed, and the way back.

import assert from 'node:assert/strict';
import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 1 });
const { page, network, test, end, api, entries, analysed, settled, fresh, button, dialogButton, noDialog, text, reads, choosePhoto, photo, go, addPhotoEntry, onAnotherPhone } = w;
const paid = async () => (await api('GET', '/session')).analyses.spent;
const field = () => page.locator('#later-note');
/** The fake Claude finds this in a photo without a note, and by the words the other one. */
const [WRONG, RIGHT] = ['Smažený sýr s hranolky', 'Kuřecí prsa s rýží'];
const WORDS = 'kuřecí s rýží';
const now = async () => (await entries())[0];
/** Until the only meal has its values by this note or correction, and nothing of it waits in the phone. */
const doneWith = (words) => until(async () => {
  const { analysis, ...entry } = await now();
  assert.deepEqual([analysis.state, analysis.correction ?? analysis.note], ['done', words]);
  assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('note').length), 0);
  return { analysis, ...entry };
}, 30000);

/** A meal just photographed, with its values on the screen. */
async function shoot() {
  await fresh();
  await choosePhoto(await photo({ hue: 90 }), 'Vyfotit');
  await untilTrue(async () => (await entries()).length === 1);
  const entry = await analysed((await now()).id);
  await reads(new RegExp(WRONG), '.meals');
  await settled();
  return entry;
}
const openNote = async (name) => {
  await button(name, { exact: true }).click();
  await field().waitFor();
};
const save = async (words, how = 'Uložit') => {
  await field().fill(words);
  await dialogButton(how).click();
  await noDialog();
};
const names = ({ items }) => items.map(({ name }) => name);

await test('the food of the note replaces what was found, and can come back', async () => {
  const entry = await shoot();
  assert.equal(entry.title, WRONG);
  const before = await paid();
  await openNote('Přidat poznámku');
  await reads(/rozpozná znovu z fotky a poznámky a nahradí to, co je tu teď\. Vrátit to jde na obrazovce jídla\./, 'dialog');
  assert.equal(await button('Rozpoznat znovu').count(), 0);
  await save(WORDS);
  const { title, items } = await doneWith(WORDS);
  assert.equal(title, RIGHT);
  assert.deepEqual(names({ items }), ['kuřecí prsa', 'rýže']);
  assert.equal(await paid(), before + 1);
  await reads(new RegExp(RIGHT), '.meals');
  assert.doesNotMatch(await text('.meals'), new RegExp(WRONG));
  // The note is there to be changed, not to be written again.
  await openNote('Změnit poznámku');
  assert.equal(await field().inputValue(), WORDS);
  await dialogButton('Uložit').click();
  await noDialog();
  assert.equal(await paid(), before + 1);

  await page.locator('.meals a[href*="zaznam"]').click();
  await reads(/Rozpoznáno znovu s poznámkou: kuřecí s rýží/, '.written');
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await reads(new RegExp(WRONG), 'h1');
  assert.deepEqual(names(await now()), names(entry));
  assert.equal(await page.locator('.written').count(), 0);
});

await test('what the person has changed is corrected, or recognised anew when asked', async () => {
  const entry = await shoot();
  // In another window: this one still has the row of a fresh meal.
  const { id, title, flags, items } = entry;
  const half = items.map((one) => ({ ...one, grams: one.grams / 2 }));
  await api('PUT', `/entries/${id}`, { ...entry, title, flags, items: half });
  await w.online();
  await until(async () => {
    await openNote('Přidat poznámku');
    const isNew = /Hodnoty jsou upravené, proto se změní jen to, co napíšeš/.test(await text('dialog'));
    if (!isNew) await dialogButton('Zrušit').click();
    assert.ok(isNew);
  });
  await reads(/nahradí i tvoje úpravy/, 'dialog');
  assert.equal(await field().inputValue(), '');
  await save('na másle');
  const corrected = await doneWith('na másle');
  assert.equal(corrected.title, WRONG);
  assert.equal(corrected.analysis.correction, 'na másle');

  await settled();
  await openNote('Přidat poznámku');
  await save(WORDS, 'Rozpoznat znovu');
  assert.deepEqual(names(await doneWith(WORDS)), ['kuřecí prsa', 'rýže']);
  await go(`/zaznam/${day()}/${id}`);
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await untilTrue(async () => names(await now()).join() === names(corrected).join());
});

await test('two notes one after another end in the last one', async () => {
  await shoot();
  await openNote('Přidat poznámku');
  await save('první');
  await until(async () => assert.equal((await now()).analysis.note, 'první'));
  await openNote('Změnit poznámku');
  assert.equal(await field().inputValue(), 'první');
  await save(WORDS);
  assert.equal((await doneWith(WORDS)).title, RIGHT);
});

await test('without a signal it waits and is sent once', async () => {
  await shoot();
  const before = await paid();
  network.down = true;
  await openNote('Přidat poznámku');
  await save(WORDS);
  await page.reload();
  await reads(/Čeká na signál|Přidává se poznámka/, '.meals');
  const lost = network.rule('POST', /\/note$/, 'lose', 1);
  network.down = false;
  await w.online();
  assert.equal((await doneWith(WORDS)).title, RIGHT);
  await sleep(1500);
  assert.equal(lost.hits, 1);
  assert.equal(await paid(), before + 1);
});

await test('a failure keeps the values and says so', async () => {
  const entry = await shoot();
  await openNote('Přidat poznámku');
  await save('odmitni');
  await until(async () => assert.equal((await now()).analysis.state, 'failed'), 20000);
  await reads(/Nový rozbor se nepovedl/, '.meals');
  assert.deepEqual((await now()).items, entry.items);
});

await test('over the daily limit the note stays and the same words can go later', async () => {
  await shoot();
  const setLimit = async (limit) => {
    const [{ id, revision }] = await api('GET', '/users');
    await api('PUT', `/users/${id}/daily-analyses`, { revision, limit });
  };
  await setLimit(await paid());
  await openNote('Přidat poznámku');
  await save(WORDS);
  await reads(/Poznámka se nepřidala\. Dnešní počet rozborů je vyčerpaný/, '.meals');
  assert.equal((await now()).title, WRONG);
  await setLimit(null);
  await openNote('Změnit poznámku');
  assert.equal(await field().inputValue(), WORDS);
  await dialogButton('Uložit').click();
  assert.equal((await doneWith(WORDS)).title, RIGHT);
});

/** The screen of a meal of three days ago, which no list of the day offers a note for. */
const PAST = day(-3);
const past = async (date = PAST) => (await api('GET', `/days/${date}`)).entries[0];
async function openPast(note = '') {
  const { id } = await addPhotoEntry({ hue: 90, note, date: PAST, time: '12:05' });
  await analysed(id);
  await fresh();
  await go(`/zaznam/${PAST}/${id}`);
  await reads(/Z čeho se to skládá/);
  return past();
}
const pastDone = (words) => until(async () => {
  const entry = await past();
  assert.deepEqual([entry.analysis.state, entry.analysis.note, entry.title], ['done', words, RIGHT]);
  return entry;
}, 30000);
const noted = page.locator('.entry-note');

await test('its own screen offers the note first, on any day', async () => {
  const entry = await openPast();
  const first = await page.locator('.entry button:not(.entry-photo button, .entry-when button)').first().textContent();
  assert.equal(first, 'Přidat poznámku');
  await openNote('Přidat poznámku');
  await reads(/rozpozná znovu z fotky a poznámky a nahradí to, co je tu teď/, 'dialog');
  await save(WORDS);
  await reads(/Počítá se znovu, zatím platí původní hodnoty|Přidává se poznámka/, '.entry');
  await pastDone(WORDS);
  await reads(/Rozpoznáno znovu s poznámkou: kuřecí s rýží/, '.written');
  await reads(new RegExp(RIGHT), 'h1');
  await openNote('Změnit poznámku');
  assert.equal(await field().inputValue(), WORDS);
  await dialogButton('Zrušit').click();
  await noDialog();
  await page.locator('.written').getByRole('button', { name: 'Vrátit' }).click();
  await reads(new RegExp(WRONG), 'h1');
  assert.deepEqual(names(await past()), names(entry));
});

await test('"Opravit" has the note before the sentence, which is for a small change', async () => {
  await openPast();
  await button('Opravit', { exact: true }).click();
  await reads(/Je to něco jiného\?.*Přidat poznámku.*Drobná změna\? Napiš, co je jinak/, 'dialog');
  assert.deepEqual(await page.locator('dialog button.primary').allTextContents(), ['Přidat poznámku']);
  // What is written there is not lost without asking.
  await page.getByLabel('Napiš, co je jinak').fill('na másle');
  await dialogButton('Přidat poznámku').click();
  await reads(/Zahodit opravu\?/, 'dialog:last-of-type');
  await dialogButton('Zahodit').click();
  await field().waitFor();
  await until(async () => assert.equal(await page.locator('dialog').count(), 1));
  await dialogButton('Zrušit').click();
  await noDialog();

  await button('Opravit', { exact: true }).click();
  await page.getByLabel('Napiš, co je jinak').fill('na másle');
  await dialogButton('Opravit větou').click();
  await noDialog();
  await reads(/Opraveno: na másle/, '.written');
  // The values are the person's now: the sentence is the one way, and says nothing of a small change.
  assert.equal(await noted.isVisible(), false);
  await button('Opravit', { exact: true }).click();
  await reads(/Napiš, co je jinak/, 'dialog');
  assert.doesNotMatch(await text('dialog'), /Drobná změna|Přidat poznámku/);
  await dialogButton('Zrušit').click();
  await noDialog();
});

await test('its own screen: a note without a signal waits there and is sent', async () => {
  const { id } = await openPast();
  network.down = true;
  await openNote('Přidat poznámku');
  await save(WORDS);
  await reads(/kuřecí s rýží/, '.entry-note');
  await reads(/Čeká na signál|Přidává se poznámka/, '.entry-note');
  // Another change would only meet it.
  assert.equal(await button('Opravit', { exact: true }).count(), 0);
  // The screen drawn again. Over a new start the phone keeps only today.
  await go(`/den/${PAST}`);
  await reads(/Přidává se poznámka|Čeká na signál/, '.meals');
  await go(`/zaznam/${PAST}/${id}`);
  await reads(/kuřecí s rýží/, '.entry-note');
  await openNote('Změnit poznámku');
  assert.equal(await field().inputValue(), WORDS);
  await dialogButton('Zrušit').click();
  await noDialog();
  network.down = false;
  await w.online();
  await pastDone(WORDS);
  await reads(/Rozpoznáno znovu s poznámkou/, '.written', 20000);
  await button('Opravit', { exact: true }).waitFor();
});

await test('its own screen: a failure keeps the values, and the same can be tried again', async () => {
  const entry = await openPast();
  await openNote('Přidat poznámku');
  await save('odmitni');
  await reads(/Nový rozbor se nepovedl, platí původní hodnoty/, '.entry', 20000);
  assert.deepEqual((await past()).items, entry.items);
  const before = await paid();
  await noted.getByRole('button', { name: 'Zkusit znovu' }).click();
  await until(async () => assert.equal(await paid(), before + 1));
  await until(async () => assert.equal((await past()).analysis.state, 'failed'), 20000);
  await reads(/Nový rozbor se nepovedl/, '.entry');
  await openNote('Změnit poznámku');
  await save(WORDS);
  await pastDone(WORDS);
});

await test('its own screen: over the daily limit it says so, and the note can go later or away', async () => {
  await openPast();
  const setLimit = async (limit) => {
    const [{ id, revision }] = await api('GET', '/users');
    await api('PUT', `/users/${id}/daily-analyses`, { revision, limit });
  };
  await setLimit(await paid());
  await openNote('Přidat poznámku');
  await save(WORDS);
  await reads(/Poznámka se nepřidala\. Dnešní počet rozborů je vyčerpaný/, '.entry-note');
  await noted.getByRole('button', { name: 'Zahodit' }).click();
  await until(async () => assert.doesNotMatch(await text('.entry-note'), /nepřidala|kuřecí/));
  await openNote('Přidat poznámku');
  await save(WORDS);
  await reads(/Poznámka se nepřidala/, '.entry-note');
  await setLimit(null);
  await openNote('Změnit poznámku');
  await dialogButton('Uložit').click();
  await pastDone(WORDS);
});

await test('its own screen at 320 px and 200 %: nothing of the note is cut', async () => {
  const { id } = await openPast();
  await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (q) => {
    await q.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 200%').replace('font: -apple-system-body;', '') });
    });
    const whole = async (what) => {
      const cut = await q.evaluate(() => [...document.querySelectorAll('.entry-note *, .written *, dialog *')]
        .filter((one) => !one.closest('svg'))
        .map((one) => [one.tagName, one.textContent.slice(0, 20), one.getBoundingClientRect(), one.scrollWidth - one.clientWidth])
        .filter(([tag, , { left, right, width }, over]) => width > 0 && (left < -1 || right > 321 || (tag === 'BUTTON' && over > 1)))
        .map(([tag, words]) => `${tag} ${words}`));
      assert.deepEqual(cut, [], what);
      assert.ok(await q.evaluate(() => document.documentElement.scrollWidth) <= 320, what);
    };
    const own = q.locator('.entry-note');
    // A new start, else it keeps the styles that it has.
    await q.goto('about:blank');
    await q.goto(`${network.url}/#/zaznam/${PAST}/${id}`);
    await own.getByRole('button', { name: 'Přidat poznámku' }).waitFor();
    await settled(q);
    assert.equal(await q.evaluate(() => getComputedStyle(document.documentElement).fontSize), '32px');
    await whole('offered');
    await q.getByRole('button', { name: 'Opravit', exact: true }).click();
    await q.locator('dialog').getByRole('button', { name: 'Opravit větou' }).waitFor();
    await whole('the ways');
    await q.locator('dialog').getByRole('button', { name: 'Přidat poznámku' }).click();
    await q.locator('#later-note').fill('odmitni');
    await whole('the sheet');
    await q.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
    await own.getByRole('button', { name: 'Zkusit znovu' }).waitFor({ timeout: 20000 });
    await whole('failed');
    await own.getByRole('button', { name: 'Změnit poznámku' }).click();
    await q.locator('#later-note').fill(WORDS);
    await q.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
    await q.locator('.written').waitFor({ timeout: 20000 });
    await settled(q);
    await whole('done');
  });
});

await end();
