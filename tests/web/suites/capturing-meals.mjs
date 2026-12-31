// The form of a new meal: photos, drafts, what waits.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { MEALS } from '../lib/diary.mjs';
import { damaged, emptyPhoto, notPhoto } from '../lib/photos.mjs';
import { day, sleep, untilTrue } from '../lib/time.mjs';
import { item, newKey, start, YOGURT } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  entries,
  addPhotoEntry,
  photo,
  settled,
  fresh,
  button,
  link,
  noDialog,
  online,
  choosePhoto,
  takePhoto,
  pickPhoto,
  openWords,
  logIn,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const write = () => button('Zapsat', { exact: true }).click();
const top = () => page.locator('dialog').last();
/** What the phone still keeps. */
const drafts = () =>
  page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).map(({ state, note }) => ({ state, note })));

await test('photo that cannot be opened: message stays, another one, text alone', async () => {
  for (const bad of [emptyPhoto, damaged(await photo()), notPhoto]) {
    await pickPhoto(bad);
    await page.getByText('nedá otevřít').waitFor();
    await write();
    await page.getByText('Bez fotky napiš').waitFor();
    assert(await page.getByText('nedá otevřít').isVisible());
    if (bad === notPhoto) break;
    await button('Zrušit').click();
    await noDialog();
  }
  await page.getByLabel('Poznámka').fill('dva rohlíky');
  await write();
  await noDialog();
  const e = await untilTrue(async () => (await entries())[0]);
  assert.equal(e.analysis.note, 'dva rohlíky');
  assert.equal(e.analysis.photo, null);
  await choosePhoto(notPhoto);
  await page.getByLabel('Poznámka').fill('s fotkou');
  await takePhoto('Vybrat jinou fotku');
  await write();
  const w = await untilTrue(async () => (await entries()).find((e) => e.analysis.photo));
  assert.equal(w.analysis.note, 's fotkou');
});

await test('draft keeps the note and a text; removed after saving, discarding, logout', async () => {
  await takePhoto();
  await page.getByLabel('Poznámka').fill('bez omáčky');
  await sleep(700);
  await page.reload();
  await page.locator('.capture-photo img').waitFor();
  assert.equal(await page.getByLabel('Poznámka').inputValue(), 'bez omáčky');
  await write();
  await noDialog();
  await untilTrue(async () => (await entries())[0]?.analysis.note === 'bez omáčky');
  await settled();
  assert.deepEqual(await drafts(), []);
  await openWords('Nové jídlo', 'dva rohlíky s máslem');
  await button('Změnit čas').click();
  await page.getByLabel('Čas').fill('07:15');
  await sleep(700);
  await page.reload();
  await page.getByLabel('Popis').waitFor();
  assert.equal(await page.getByLabel('Popis').inputValue(), 'dva rohlíky s máslem');
  const time =
    (await page.locator('dialog').innerText()) +
    (await page
      .getByLabel('Čas')
      .inputValue()
      .catch(() => ''));
  assert.match(time, /7:15/);
  await button('Zrušit').click();
  await page.getByText('Zahodit text?').waitFor();
  await top().getByRole('button', { name: 'Zahodit' }).click();
  await noDialog();
  await settled();
  assert.deepEqual(await drafts(), []);
  await openWords('Nové jídlo', 'tajný text');
  // A text is kept only after a pause in the writing.
  await sleep(700);
  await page.goto(network.url + '/#/settings');
  await page.reload();
  await button('Odhlásit', { exact: true }).click();
  await page.getByText('Rozepsané jídlo se zahodí').waitFor();
  await top().getByRole('button', { name: 'Odhlásit' }).click();
  await page.getByLabel('Jméno').waitFor();
  assert.deepEqual(await drafts(), []);
  assert.equal(await page.getByText('Přihlášení vypršelo').count(), 0);
  await logIn();
  await page.locator('.left').waitFor();
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('a photo whose sending fails inside the browser arrives without a tap', async () => {
  await page.evaluate(() => {
    const { fetch } = window;
    window.fetch = (...request) => {
      if (!(request[1]?.body instanceof Blob)) return fetch(...request);
      window.fetch = fetch;
      window.refused = true;
      return Promise.reject(new TypeError('Load failed'));
    };
  });
  await choosePhoto(await photo(), 'Vyfotit');
  const [entry] = await untilTrue(async () => {
    const found = await entries();
    return found.length === 1 && found[0].analysis.photo && found;
  });
  assert.equal(await page.evaluate(() => window.refused), true);
  assert(entry.analysis.photo.large !== false);
  await settled();
  assert.deepEqual(await drafts(), []);
});

await test('every waiting meal says why and can be taken back', async () => {
  await context.setOffline(true);
  for (const x of ['jedna', 'dva', 'tři']) {
    await openWords('Nové jídlo', x);
    await write();
    await noDialog();
  }
  await settled();
  assert.equal(await page.locator('.counting').count(), 3);
  await untilTrue(async () => (await page.getByText('Čeká na signál').count()) === 3);
  assert.equal(await page.locator('.counting').getByRole('button', { name: 'Vrátit' }).count(), 3);
  // No question: it can be brought back.
  await page.locator('.counting').filter({ hasText: 'dva' }).getByRole('button', { name: 'Vrátit' }).click();
  await untilTrue(async () => (await page.locator('.counting').count()) === 2);
  await page.locator('.just-written').getByText('Zahozeno dva').waitFor();
  await context.setOffline(false);
  await untilTrue(async () => (await entries()).length === 2);
  assert(!(await entries()).some((e) => e.analysis.note === 'dva'));
});

/** The words that the server has for the meal, whether they came before its analysis or after it. */
const saidOf = async (id) => (({ note, correction }) => correction ?? note)((await entries()).find((e) => e.id === id).analysis);

await test('a note added to a fresh meal is not lost by one tap', async () => {
  await choosePhoto(await photo(), 'Vyfotit');
  const row = page.locator('.counting');
  await row.getByRole('button', { name: 'Vrátit' }).waitFor();
  await untilTrue(async () => (await entries()).length === 1);
  await button('Přidat poznámku').click();
  await page.locator('#later-note').fill('jen půlka');
  await button('Uložit', { exact: true }).click();
  // The row says so only until the meal is counted.
  const [{ id }] = await entries();
  await untilTrue(async () => await saidOf(id) === 'jen půlka');
  await settled();
  assert.equal(await button('Vrátit').count(), 0);
  // Deleting is on its screen, with a way back.
  await page.locator('.meals a[href*="entries"]').click();
  await button('Smazat záznam').click();
  await button('Vrátit').click();
  await settled();
  assert.equal((await entries()).length, 1);
});

/**
 * From now on `what` of the store of this page (get, put, delete) takes `ms` once it was asked for, and so does
 * all behind it; `isStoreSlow` says that it has begun. With `only` just for a job that has something there.
 */
const slowStore = (what, ms, only = null) => page.evaluate(([what, ms, only]) => {
  const { [what]: ask } = IDBObjectStore.prototype;
  IDBObjectStore.prototype[what] = function slowly(asked) {
    const request = ask.call(this, asked);
    if (only === null || asked[only]?.length) {
      globalThis.isStoreSlow = true;
      const until = Date.now() + ms;
      const goOn = () => { if (Date.now() < until) this.count().onsuccess = goOn; };
      goOn();
    }
    return request;
  };
}, [what, ms, only]);
/** Nothing is on its way and the store of the phone has done all that it was asked for. */
const atRest = () => untilTrue(async () => page.evaluate(async () => {
  const { atRest: isAtRest, unsent } = await import('/js/queue.js');
  const before = JSON.stringify(unsent('meal', 'note').map(({ key }) => key));
  await new Promise((resolve) => { setTimeout(resolve, 2500); });
  return isAtRest() && before === JSON.stringify(unsent('meal', 'note').map(({ key }) => key));
}));

await test('a note saved just when the phone is done with the meal gets to its entry', async () => {
  // Another meal still waits in the phone, and what is written into it takes long.
  const refused = network.rule('POST', /entries.analyse/, 'refuse', 1);
  await choosePhoto(await photo(), 'Vyfotit');
  await page.getByText('Tohle server nevezme.').waitFor();
  assert.equal(refused.hits, 1);
  await slowStore('put', 1500, 'others');
  network.rule('POST', /entries.analyse/, 'slow', 1, 1200);
  await choosePhoto(await photo(), 'Vyfotit');
  await page.locator('.counting').getByRole('button', { name: 'Přidat poznámku' }).click();
  await page.locator('#later-note').fill('jen půlka');
  await page.waitForFunction(() => globalThis.isStoreSlow);
  await button('Uložit', { exact: true }).click();
  await noDialog();
  const [{ id }] = await entries();
  await untilTrue(async () => await saidOf(id) === 'jen půlka');
});

await test('a note saved while the sent meal is being deleted from the phone does not come back over a later one', async () => {
  network.rule('POST', /entries.analyse/, 'slow', 1, 1200);
  await choosePhoto(await photo(), 'Vyfotit');
  await page.locator('.counting').getByRole('button', { name: 'Přidat poznámku' }).click();
  await page.locator('#later-note').fill('jen půlka');
  await slowStore('delete', 1200);
  await page.waitForFunction(() => globalThis.isStoreSlow);
  await button('Uložit', { exact: true }).click();
  await noDialog();
  const [{ id }] = await entries();
  await untilTrue(async () => await saidOf(id) === 'jen půlka');
  await atRest();
  await untilTrue(async () => (await entries())[0].analysis.state === 'done');
  const { revision } = (await entries())[0];
  await api('POST', `/entries/${id}/analyse`, { revision, correction: 'jen třetina' });
  await fresh();
  await atRest();
  assert.equal(await saidOf(id), 'jen třetina');
});

for (const comesBack of [false, true]) {
  await test(`a meal taken back while the store is slow ${comesBack ? 'comes back once' : 'is not written after the next start'}`, async () => {
    await slowStore('get', 1000);
    await slowStore('delete', 500);
    await choosePhoto(await photo(), 'Vyfotit');
    await page.locator('.counting').getByRole('button', { name: 'Vrátit' }).click();
    if (comesBack) await page.locator('.just-written').getByRole('button').first().click();
    await atRest();
    await fresh();
    await atRest();
    assert.equal((await entries()).length, comesBack ? 1 : 0);
    assert.deepEqual(await drafts(), []);
  });
}

await test('a note written while the server refuses the meal stays with it', async () => {
  network.rule('POST', /entries.analyse/, 'hold', 1);
  await choosePhoto(await photo(), 'Vyfotit');
  await page.locator('.counting').getByRole('button', { name: 'Přidat poznámku' }).click();
  await page.locator('#later-note').fill('jen půlka');
  network.rule('POST', /entries.analyse/, 'refuse', 1);
  await page.evaluate(async () => { const { tryAgain, unsent } = await import('/js/queue.js'); await tryAgain(unsent('meal')[0].key); });
  await page.waitForFunction(async () => (await import('/js/queue.js')).unsent('meal')[0]?.state === 'refused');
  await button('Uložit', { exact: true }).click();
  await noDialog();
  assert.deepEqual((await drafts()).map(({ note }) => note), ['jen půlka']);
});

await test('a small barcode on the photo: written at once, and the product is offered instead', async () => {
  await choosePhoto(codePhoto(YOGURT, { module: 2.4 }), 'Vyfotit');
  await untilTrue(async () => (await entries()).length === 1);
  // A look that fails first does not forget which meal the product replaces.
  const cut = network.rule('GET', /^\/api\/barcodes\//, 'cut', 99);
  await button('Ukázat výrobek').click();
  await page.getByText(/bez signálu|signál/i).first().waitFor();
  cut.times = 0;
  await online();
  await page.locator('.advice').waitFor();
  // Who only looks keeps the photo.
  assert.equal((await entries()).length, 1);
  await button('Zapsat', { exact: true }).click();
  await page.getByText('Smazáno').waitFor();
  await untilTrue(async () => {
    const all = await entries();
    return all.length === 1 && all[0].items[0]?.code === YOGURT;
  }, 20000);
});

await test('a fresh photo taken back can still come back', async () => {
  await choosePhoto(await photo(), 'Vyfotit');
  await untilTrue(async () => (await entries()).length === 1);
  await page.locator('.meals a[href*="entries"]').waitFor();
  await button('Vrátit').click();
  await page.getByText('Smazáno').waitFor();
  await button(/^Vrátit: /).click();
  await settled();
  assert.equal(await page.locator('.meals a[href*="entries"]').count(), 1);
  assert.equal((await entries()).length, 1);
});

await test('Escape asks', async () => {
  await openWords('Nové jídlo', 'něco');
  for (let i = 0; i < 3; i++) {
    await page.keyboard.press('Escape');
    await page.getByText('Zahodit text?').waitFor();
    await page.keyboard.press('Escape');
    await untilTrue(async () => (await page.locator('dialog').count()) === 1);
  }
  assert.equal(await page.getByLabel('Popis').inputValue(), 'něco');
  await page.getByLabel('Popis').fill('');
  await page.keyboard.press('Escape');
  await noDialog();
  await settled();
  assert.deepEqual(await drafts(), []);
});

await test('a long note is shortened', async () => {
  await addPhotoEntry({ date: day(0), note: ('odmitni ' + 'velmi dlouhá poznámka '.repeat(30)).slice(0, 500) });
  await sleep(1200);
  await page.reload();
  await page.locator('a.meal').click();
  await page.locator('.entry h1').waitFor();
  const h = await page.locator('.entry h1').first().innerText();
  assert(h.length < 75 && h.endsWith('…'), h);
});

await test('login page says why, not what waits', async () => {
  await context.setOffline(true);
  await openWords('Nové jídlo', 'tajná svačina');
  await write();
  await noDialog();
  await context.setOffline(false);
  await context.clearCookies();
  await page.reload();
  await page.getByText('Přihlášení vypršelo').waitFor();
  const x = await page.locator('body').innerText();
  assert(!/1 jídlo|svačin|čeká/.test(x), x);
  await logIn();
  await page.locator('.left').waitFor();
  await untilTrue(async () => (await entries()).length === 1);
});

await test('at least so much over the limit; the bar and no advice', async () => {
  await addPhotoEntry({
    date: day(0),
    time: '12:00',
    meal: 'lunch',
    title: 'Smažený sýr',
    hue: 50,
    items: [item('sýr', 300, 900, 20, 60, 60, 64)],
  });
  await settled();
  await api('POST', '/entries', { key: newKey(), date: day(0), time: '12:10', title: 'nic', items: [item('x', 1, 1, 0, 0, 0)] });
  const r = await addPhotoEntry({ date: day(0), time: '12:20', note: 'odmitni to' });
  await untilTrue(async () => (await entries()).find((e) => e.id === r.id).analysis.state === 'failed');
  await page.reload();
  await page.getByText('Dnes přes limit nejméně o').waitFor();
  await page.getByText('čeká na tebe').waitFor();
  await page.locator('a.meal').filter({ hasText: 'Smažený sýr' }).click();
  await page.getByText('nejméně 14 g přes limit').waitFor();
  assert.equal(await page.locator('.fitting').count(), 0);
  assert.equal(await page.locator('.impact .butter.over').count(), 1);
  await button('Ukázat celou fotku').click();
  await page.keyboard.press('Escape');
  await noDialog();
});

await test('back after deleting; deleted elsewhere; offline said', async () => {
  const mk = () => addPhotoEntry({ date: day(0), ...MEALS[1] });
  await mk();
  await page.reload();
  await page.locator('a.meal').click();
  await button('Smazat záznam').click();
  // No question, for a while there is a way back where it stood.
  await button('Vrátit').waitFor();
  await page.getByText('Dnes ještě nic').waitFor();
  await page.goBack().catch(() => {});
  await settled();
  assert.equal(await page.getByText('Nejde to načíst').count(), 0);
  assert.equal(await page.locator('.left').count(), 1);
  const e = await mk();
  await fresh();
  await page.locator('a.meal').click();
  await page.locator('.portions').waitFor();
  await context.setOffline(true);
  await untilTrue(async () => {
    await page.evaluate(() => dispatchEvent(new Event('online')));
    return await page.getByText('Množství, tuk navíc, poznámka, oprava větou a potíže se odešlou samy, ostatní úpravy teď uložit nejde.').isVisible();
  });
  await context.setOffline(false);
  await untilTrue(async () => (await page.getByText('úpravy teď uložit nejde').count()) === 0, 20000);
  await api('DELETE', '/entries/' + e.id);
  await untilTrue(async () => await page.getByText('Dnes ještě nic').isVisible(), 40000);
});

await test('unsaved limits ask; hung storage shows work', async () => {
  await link('Nastavení').click();
  await page.getByLabel('Na celý den').fill('33');
  await link('Zpět').click();
  await page.getByText('Odejít bez uložení?').waitFor();
  await button('Zůstat').click();
  await noDialog();
  assert.equal(await page.getByLabel('Na celý den').inputValue(), '33');
  await page.goBack().catch(() => {});
  await page.getByText('Odejít bez uložení?').waitFor();
  await button('Odejít').click();
  await page.locator('.left').waitFor();
  assert.equal((await api('GET', '/profile')).profile.diet.limits.day, 50);
  await link('Nastavení').click();
  await page.getByLabel('Na celý den').fill('51');
  await button('Uložit dietu').click();
  await page.getByText('Uloženo.').waitFor();
  await link('Zpět').click();
  await page.locator('.left').waitFor();
  await page.evaluate(() => {
    IDBFactory.prototype.open = () => ({});
  });
  await openWords('Nové jídlo', 'pomalé');
  await write();
  await button('Zapisuju…').waitFor();
  await noDialog();
  await untilTrue(async () => (await entries()).length === 1);
});

await end();
