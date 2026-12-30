// A note for a meal that has its values: a new estimate from the photo and the
// note, or a correction of what the person has changed, and the way back.

import assert from 'node:assert/strict';
import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const w = await start({ beforeEach: 'startOver', analysisDelay: 1 });
const { page, network, test, end, api, entries, analysed, settled, fresh, button, dialogButton, noDialog, text, reads, choosePhoto, photo, go } = w;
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
  await reads(/rozpozná znovu z fotky a poznámky a nahradí to, co je tu teď\. Vrátit to jde po otevření jídla\./, 'dialog');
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

await end();
