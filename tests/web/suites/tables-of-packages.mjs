// A photo of the table on a package instead of copying it: one look, and the
// product is saved and written.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { unknownCode } from '../lib/codes.mjs';
import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, entries, photo, startOver, fresh, button, link, reads, text, settled, online, typeCode, choosePhoto, addMeal,
  addPhotoEntry, analysed, setHidden,
} = await start({ analysisDelay: 1 });

const foods = () => api('GET', '/foods');
const theEntry = async () => (await untilTrue(async () => (await entries()).length === 1 && entries()))[0];
const DOUBT = { code: 'more_energy', message: 'Energie je víc, než kolik dají živiny. Zkontroluj tuky.' };
const picture = await photo({ hue: 200 });

let code;
/** Changes what the model has read: it gets the label, or gives a failure back. */
const readsAs = (change) => {
  network.rewrite = (path, body) => {
    if (!/^\/api\/queries\/\d+$/.test(path)) return null;
    const query = JSON.parse(body);
    if (query.analysis?.state !== 'done') return null;
    const failure = change(query.label);
    return JSON.stringify(failure ? { ...query, label: null, analysis: { ...query.analysis, state: 'failed', failure } } : query);
  };
};
const testTable = (name, body) => test(name, async () => {
  network.rewrite = null;
  await startOver();
  code = unknownCode();
  await body();
});
const photographTable = async () => {
  await typeCode(code);
  await choosePhoto(picture, 'Vyfotit tabulku');
};
/** How many photos of a table the server was told to forget: they are of no use any more. */
const forgotten = () => network.seen.filter((one) => one.startsWith('DELETE /api/keys/')).length;
const confirm = () => button('Sedí, zapsat').click();

await testTable('it is right: one tap saves the food and writes it', async () => {
  await photographTable();
  await reads(/Čte se tabulka/);
  await reads(/Sedí to s obalem/);
  await page.getByLabel('Jiné množství').fill('25');
  await reads(/Tuk se vejde/);
  await confirm();
  const { items: [item] } = await theEntry();
  const [food] = await foods();
  assert.deepEqual([food.name, food.codes, food.per_100.fat], ['Ovesné sušenky, Mlýnek', [code], 18]);
  assert.deepEqual([item.fat, item.code, item.source], [4.5, code, 'own_food']);
  await until(() => assert.equal(forgotten(), 1));
  await until(async () => assert.doesNotMatch(await text(), /Načtené kódy/));
});

await testTable('too much fat for the meal is said by the phone, and one tap still does all', async () => {
  await photographTable();
  await reads(/Radši ne \| Je v tom 18 g tuku, vejde se nejvýš 15 g.*Sedí to s obalem/);
  // It is what has to be read from the package.
  assert.match(await page.locator('.package-values .main').innerText(), /Tuky\s+18\sg/);
  assert.equal(await button('Sedí, posoudit').count(), 0);
  assert.equal((await foods()).length, 0, 'nothing counts before the tap');
  await button('18 g tuku, i tak zapsat').click();
  const { items: [item] } = await theEntry();
  assert.deepEqual([item.fat, (await foods()).length], [18, 1]);
});

await testTable('nobody is asked whether jam is fried; crisps are', async () => {
  readsAs((label) => { Object.assign(label, { name: 'Meruňkový džem', flags: [] }); Object.assign(label.per_100, { kcal: 290, fat: 0.1, fat_high: 0.1, saturated_fat: 0 }); });
  await photographTable();
  await reads(/Tuk se vejde/);
  await reads(/Nic smaženého, tučného ani ostrého, podle údajů o výrobku/);
  assert.doesNotMatch(await text(), /Je v tom něco z tohohle/);
  await confirm();
  const { flags } = await theEntry();
  assert.equal((await api('GET', `/barcodes/${code}`)).product.flags_from, 'product');
  // Nobody has said it, so the food does not say it either and it is told anew.
  assert.deepEqual([flags, (await foods())[0].flags], [[], null]);

  await startOver();
  code = unknownCode();
  readsAs((label) => { Object.assign(label, { name: 'Brambůrky', flags: ['fried'] }); });
  await photographTable();
  await reads(/Pozor: smažené/);
  assert.doesNotMatch(await text(), /Je v tom něco z tohohle/);
  // A few of them have little fat, but fried they stay.
  await page.getByLabel('Jiné množství').fill('10');
  await reads(/Opatrně \| Pozor: smažené/);
  await button('Smažené, i tak zapsat').waitFor();
  // What the person says stays.
  await button('Změnit', { exact: true }).click();
  await page.locator('[data-focus="flag-spicy"]').click();
  await button(/i tak zapsat/).click();
  await theEntry();
  assert.deepEqual([...(await foods())[0].flags].sort(), ['fried', 'spicy']);
});

/** The day with `fat` at the present meal, already on the phone. */
const eatenNow = async (fat) => {
  await addMeal('Polévka', fat, 'lunch', { time: '12:30' });
  await fresh();
};
await testTable('the phone is never milder than the server: two thirds, and what the meal has had', async () => {
  await photographTable();
  await reads(/Sedí to s obalem/);
  await page.getByLabel('Jiné množství').fill('80');
  await reads(/Opatrně \| Je v tom 14 g tuku z 15 g na jídlo/);
  await button('14 g tuku, i tak zapsat').waitFor();
  await page.getByLabel('Jiné množství').fill('55');
  await reads(/Tuk se vejde/);
  await button('Sedí, zapsat').waitFor();

  await startOver();
  await eatenNow(6);
  await photographTable();
  await reads(/Sedí to s obalem/);
  await page.getByLabel('Jiné množství').fill('40');
  await reads(/Opatrně \| S tím, co už bylo, je to 13 g tuku z 15 g na jídlo/);
  await button('Celkem 13 g tuku, i tak zapsat').waitFor();
  await page.getByLabel('Jiné množství').fill('60');
  await reads(/Radši ne \| Je v tom 11 g tuku, vejde se nejvýš 9 g/);
});

/** Until nothing calms: the server is to be asked, or something is said against it. */
const neverCalm = async () => {
  await reads(/Posoudí se, až hodnoty potvrdíš/);
  assert.doesNotMatch(await text(), /Tuk se vejde/);
  assert.deepEqual([await button('Sedí, posoudit').count(), await button('Sedí, zapsat').count()], [1, 0]);
};
const readsWithFat = (fat) => readsAs((label) => { Object.assign(label.per_100, { kcal: 290 + 9 * fat, fat, fat_high: fat, saturated_fat: 0 }); });
await testTable('a lunch that is still being analysed: nothing calms until its fat is known', async () => {
  readsWithFat(6);
  const { rewrite } = network;
  let isDone = false;
  network.rewrite = (path, body) => {
    if (isDone || !/^\/api\/days\//.test(path)) return rewrite(path, body);
    // As it is before the model has answered.
    const today = JSON.parse(body);
    const entries = today.entries.map((entry) => ({ ...entry, items: [], analysis: { ...entry.analysis, state: 'running' } }));
    return JSON.stringify({ ...today, entries, now: today.now && { ...today.now, left: 15 } });
  };
  const lunch = await addPhotoEntry({ note: 'kuře s rýží', time: '12:30', meal: 'lunch' });
  await analysed(lunch.id);
  await fresh();
  await photographTable();
  await reads(/Sedí to s obalem/);
  await neverCalm();
  await sleep(2500);
  await neverCalm();
  // Then it is known, and the page finds out by itself.
  isDone = true;
  await until(async () => assert.equal(await button('Sedí, posoudit').count(), 0));
});

await testTable('a meal from elsewhere counts as soon as the table is read, and while it is looked at', async () => {
  readsWithFat(9);
  await fresh();
  // Written by a shortcut or another phone: this one has not heard of it.
  await addMeal('Polévka', 4, 'lunch', { time: '12:30' });
  await photographTable();
  await reads(/S tím, co už bylo, je to 13 g tuku z 15 g na jídlo/);
  await addMeal('Řízek', 30, 'lunch', { time: '12:31' });
  await reads(/Radši ne \| Je v tom 9 g tuku, už se nevejde nic/);
  await button('9 g tuku, i tak zapsat').waitFor();
});

await testTable('back from the background, or without a signal, nothing calms before today is loaded', async () => {
  readsWithFat(6);
  await photographTable();
  await button('Sedí, zapsat').waitFor();
  await setHidden(true);
  await addMeal('Řízek', 30, 'lunch', { time: '12:31' });
  const rule = network.rule('GET', /^\/api\/days\//, 'cut', 99);
  await setHidden(false);
  await neverCalm();
  rule.times = 0;
  await online();
  await reads(/Radši ne \| Je v tom 6 g tuku, už se nevejde nic/);
});

/** A meal from this phone that gets to the server only as far as the rules of the network let it. */
const eatFromPhone = (moment) => page.evaluate(async (at) => {
  const { send } = await import('/js/queue.js');
  await send({ kind: 'meal', note: 'smažený sýr', moment: at });
}, moment);
const breakfast = (date) => ({ date, time: '08:00', meal: 'breakfast' });
await testTable('another meal of the day still on its way: nothing calms, what speaks against is said', async () => {
  readsWithFat(6);
  network.rule('POST', /^\/api\/entries/, 'cut', 99);
  await eatFromPhone(breakfast(day(0)));
  await photographTable();
  await neverCalm();
  await page.getByLabel('Jiné množství').fill('300');
  await reads(/Radši ne \| Je v tom 18 g tuku/);
  await page.getByLabel('Jiné množství').fill('100');
  await neverCalm();
  network.clear();
});

await testTable('a correction said without a signal: nothing calms until the server has it, a weight changes nothing', async () => {
  readsWithFat(6);
  const { id } = await addMeal('Kuře', 2, 'breakfast', { time: '08:00' });
  await fresh();
  network.rule('POST', /^\/api\/entries/, 'cut', 99);
  network.rule('PUT', /^\/api\/weights/, 'cut', 99);
  const send = (job) => page.evaluate(async (it) => { await (await import('/js/queue.js')).send(it); }, job);
  await send({ kind: 'weight', date: day(0), kg: 80, sure: false, known: null, own: false });
  await photographTable();
  await button('Sedí, zapsat').waitFor();
  await send({ kind: 'correct', entry: { id }, sentence: 'bylo to smažené' });
  await neverCalm();
  network.clear();
});

await testTable('another scan that is not written, and a deleted trouble, are no food: the verdict stays', async () => {
  readsWithFat(6);
  const { id } = await api('POST', '/troubles', { key: newKey(), date: day(0), time: '07:00', strength: 1 });
  network.rule('GET', /^\/api\/barcodes\/8590000000022/, 'cut', 99);
  network.rule('DELETE', /^\/api\/troubles/, 'cut', 99);
  await page.evaluate(async ({ trouble, date }) => {
    const { startScan } = await import('/js/scans.js');
    const { removeTrouble } = await import('/js/troubles.js');
    await startScan({ barcode: '8590000000022', moment: { date, time: '08:00', meal: 'breakfast' } });
    await removeTrouble({ id: trouble, date, time: '07:00' });
  }, { trouble: id, date: day(0) });
  await photographTable();
  await button('Sedí, zapsat').waitFor();
  await reads(/Tuk se vejde/);
  network.clear();
});

await testTable('a refused meal of the day is eaten too; one of another day changes nothing', async () => {
  readsWithFat(6);
  const refused = network.rule('POST', /^\/api\/entries/, 'refuse', 2);
  await eatFromPhone(breakfast(day(-2)));
  await until(() => assert.equal(refused.hits, 1));
  await photographTable();
  await button('Sedí, zapsat').waitFor();
  await reads(/Tuk se vejde/);
  await eatFromPhone(breakfast(day(0)));
  await until(() => assert.equal(refused.hits, 2));
  await neverCalm();
  await sleep(2500);
  await neverCalm();
});

await testTable('at another meal, or with one on its way, only the server can judge it', async () => {
  await photographTable();
  await reads(/Sedí to s obalem/);
  await button('Změnit čas').click();
  await page.locator('#when-meal').selectOption('late_snack');
  await page.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
  await button('Sedí, posoudit').waitFor();

  await startOver();
  await fresh();
  await photographTable();
  await reads(/Sedí to s obalem/);
  await button(/i tak zapsat/).waitFor();
  network.rule('POST', /^\/api\/entries/, 'cut', 99);
  await page.evaluate(async (moment) => {
    const { send } = await import('/js/queue.js');
    await send({ kind: 'again', source: { item: { name: 'Rohlík', grams: 50 } }, title: 'Rohlík', totals: { fat: 1, fat_high: 1 }, factor: null, flags: [], moment });
  }, { date: day(0), time: '13:00' });
  await button('Sedí, posoudit').waitFor();
  network.clear();
});

await testTable('what the person said comes first, and either name may hint at more', async () => {
  const jam = (label) => { Object.assign(label, { name: 'Džem', flags: [], is_open: false }); Object.assign(label.per_100, { fat: 0.1, fat_high: 0.1, saturated_fat: 0 }); };
  const said = async (about, change) => page.evaluate(async ([known, read]) => {
    const { flagsRead } = await import('/js/flags.js');
    return flagsRead(read, known);
  }, [about, (() => { const label = { per_100: {} }; jam(label); change?.(label); return label; })()]);
  const none = { flags: null, flags_from: null };
  assert.deepEqual(await said(null), { flags: [], flags_from: 'product' });
  assert.deepEqual(await said({ flags: ['spicy'], flags_from: 'own_food', is_open: false }), { flags: ['spicy'], flags_from: 'own_food' });
  assert.deepEqual(await said({ flags: ['spicy'], flags_from: 'last', is_open: true }), { flags: ['spicy'], flags_from: 'last' });
  assert.deepEqual(await said({ flags: null, flags_from: null, is_open: true }), none);
  assert.deepEqual(await said({ flags: [], flags_from: 'product', is_open: false }, (label) => { label.flags = null; label.is_open = true; }), none);
  assert.deepEqual(await said({ flags: ['cream'], flags_from: 'product', is_open: true }, (label) => { label.flags = null; }), { flags: ['cream'], flags_from: 'product' });
});

await testTable('on another day only the server knows what is left, so it is asked first', async () => {
  await photographTable();
  await reads(/Sedí to s obalem/);
  await button('Změnit čas').click();
  await page.locator('#when-date').fill(day(-3));
  await page.locator('dialog').getByRole('button', { name: /Uložit|Hotovo|Použít|Změnit/ }).click();
  await reads(/Posoudí se, až hodnoty potvrdíš/);
  assert.equal(await button('Sedí, zapsat').count(), 0);
  await button('Sedí, posoudit').click();
  await reads(/Radši ne.*limit na jídlo/);
  await button('Zapsat', { exact: true }).waitFor();
  assert.equal((await foods()).length, 1);
});

/** Reads the table for a question and takes `amount` of it with nothing special in it; `move` changes the time. */
const askAbout = async (amount, move) => {
  await fresh();
  await choosePhoto(codePhoto(code), 'Můžu tohle?');
  await button('Vyfotit tabulku').waitFor();
  await choosePhoto(picture, 'Vyfotit tabulku');
  await reads(/Sedí to s obalem/);
  await page.getByLabel('Jiné množství').fill(String(amount));
  await button('nic z toho').click();
  await move?.();
};
const toBreakfast = async () => {
  await button('Změnit čas').click();
  await page.locator('#when-time').fill('08:30');
  await page.locator('#when-meal').selectOption('breakfast');
  await page.locator('dialog').getByRole('button', { name: 'Uložit' }).click();
  await reads(/8:30/);
};
/** Notes whether it could ever be written while nothing was said about it. */
const watchTheButton = () => page.evaluate(() => {
  window.unsaid = [];
  const look = () => {
    const main = document.querySelector('.product-bar .primary');
    if (/Počítám/.test(document.querySelector('.product .advice')?.textContent ?? '') && main && !main.disabled && /^Zapsat( výrobek)?$/.test(main.textContent)) window.unsaid.push(performance.now());
  };
  new MutationObserver(look).observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true });
});
// Two answers race here, so it is tried several times.
for (const [name, amount, move] of [['', 90, null], [' at an earlier meal', 50, toBreakfast]]) {
  for (const round of [1, 2, 3, 4]) {
    await testTable(`another amount${name} is judged at once, not after half a minute (${round})`, async () => {
      if (move) await addMeal('Koláč', 14, 'breakfast', { time: '08:00' });
      await askAbout(amount, move);
      await watchTheButton();
      const start = Date.now();
      await button('Sedí, posoudit').click();
      await reads(/Radši ne.*limit na jídlo/);
      const took = Date.now() - start;
      assert.ok(took < 5000, `${took} ms`);
      await button(/^Zapsat( výrobek)?$/).waitFor();
      assert.deepEqual(await page.evaluate(() => window.unsaid), []);
    });
  }
}

await testTable('a judgement that does not come holds nobody up for long, and the button says so', async () => {
  await askAbout(90);
  await button('Sedí, posoudit').click();
  await reads(/Radši ne.*limit na jídlo/);
  const rule = network.rule('GET', /^\/api\/barcodes/, 'hold', 99);
  await page.getByLabel('Jiné množství').fill('95');
  await until(async () => assert.ok(await button('Posuzuje se…').isDisabled()));
  const start = Date.now();
  await button('Zapsat bez posouzení').waitFor();
  assert.ok(Date.now() - start < 5000);
  rule.times = 0;
  await button('Zapsat bez posouzení').click();
  const { items: [item] } = await theEntry();
  assert.equal(item.grams, 95);
});

await testTable('a name that was not on the photo is asked for, and not forgotten', async () => {
  readsAs((label) => { Object.assign(label, { name: null, doubts: [DOUBT] }); label.per_100.fat_high = 25; });
  await photographTable();
  await reads(/Jak se to jmenuje/);
  await reads(/Zkontroluj tuky/);
  await page.getByLabel('Jiné množství').fill('20');
  await confirm();
  await until(async () => assert.ok(await page.getByLabel('Jak se to jmenuje?').evaluate((input) => input === document.activeElement)));
  assert.equal((await entries()).length, 0);
  await page.getByLabel('Jak se to jmenuje?').fill('Sušenky');
  await button('nic z toho').click();
  await settled();
  assert.equal(await page.getByLabel('Jak se to jmenuje?').inputValue(), 'Sušenky');
  await confirm();
  const { title, flags } = await theEntry();
  assert.deepEqual([title, flags, (await foods())[0].flags], ['Sušenky', [], []]);
});

await testTable('who asks whether it is all right gets the judgement first', async () => {
  await fresh();
  await choosePhoto(codePhoto(code), 'Můžu tohle?');
  await button('Vyfotit tabulku').waitFor();
  await choosePhoto(picture, 'Vyfotit tabulku');
  await reads(/Sedí to s obalem/);
  await button('Sedí, posoudit').click();
  await reads(/Radši ne.*limit na jídlo/);
  await button(/^Zapsat/).waitFor();
  assert.equal((await entries()).length, 0);
  // Its photo is given back before the next test counts its own ones.
  await until(() => assert.equal(forgotten(), 1));
});

await testTable('no table on the photo: another photo, a value corrected in the form', async () => {
  readsAs(() => ({ code: 'no_label', message: 'Na fotce není tabulka hodnot, kterou by šlo přečíst.' }));
  await photographTable();
  await reads(/není tabulka/);
  network.rewrite = null;
  await choosePhoto(picture, 'Vyfotit znovu');
  await reads(/Sedí to s obalem/);
  assert.equal(forgotten(), 1);
  await link('Opravit').click();
  await page.waitForURL(/package$/);
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '18');
  await page.getByLabel('Tuky (g)').fill('17');
  await button('Uložit', { exact: true }).click();
  await page.waitForURL(/scan\/[\w-]+$/);
  assert.equal((await foods())[0].per_100.fat, 17);
  await until(() => assert.equal(forgotten(), 2));
});

await testTable('a value that cannot be read is left to the person', async () => {
  readsAs((label) => { Object.assign(label.per_100, { fat: null, fat_high: null }); label.missing = ['fat']; });
  await photographTable();
  await reads(/nepodařilo přečíst všechno/);
  await link('Doplnit podle obalu').click();
  await page.waitForURL(/package$/);
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '452');
});

await testTable('without a signal the photo waits, and the day says when it is read', async () => {
  network.down = true;
  await typeCode(code);
  await reads(/Čeká na signál/);
  await choosePhoto(picture, 'Vyfotit tabulku');
  await reads(/Fotka tabulky je uložená/);
  await link('Zpět').click();
  await reads(/Fotka tabulky čeká na signál/);
  await page.reload();
  await page.locator('.left').waitFor();
  network.down = false;
  await online();
  await reads(/Tabulka je přečtená, zkontroluj ji/);
  await page.locator('[data-focus^=scan-]').click();
  await page.getByLabel('Jiné množství').fill('25');
  await confirm();
  await theEntry();
});

await end();
