// The form of a new meal: photos, drafts, what waits.

import assert from 'node:assert/strict';

import { MEALS } from '../lib/diary.mjs';
import { day, sleep, untilTrue } from '../lib/time.mjs';
import { start, item, newKey, NAME } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  newPhone,
  test,
  end,
  api,
  entries,
  addPhotoEntry,
  settled,
  fresh,
  button,
  link,
  noDialog,
  choosePhoto,
  openWords,
  logIn,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const camera = (file) => choosePhoto(file);
const write = () => button('Zapsat', { exact: true }).click();
const top = () => page.locator('dialog').last();
/** What the phone still keeps. */
const drafts = () =>
  page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).map(({ state, note }) => ({ state, note })));
const gallery = async (file, where = page) => {
  await button('Jinak', {}, where).click();
  await choosePhoto(file, where.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }), where);
};
/** Another phone of the same person, with a clock or a size of its own. */
const phone = async (options, body) => {
  const other = await newPhone(options);
  try {
    await body(await other.newPage());
  } finally {
    await other.close();
  }
};
const logInHere = async (where) => {
  await logIn(NAME, where);
  await where.locator('.left').waitFor();
};

await test('photo that cannot be opened: message stays, another one, text alone', async () => {
  for (const bad of ['empty.jpg', 'damaged.jpg', 'notphoto.jpg']) {
    await gallery(bad);
    await page.getByText('nedá otevřít').waitFor();
    await write();
    await page.getByText('Bez fotky napiš').waitFor();
    assert(await page.getByText('nedá otevřít').isVisible());
    if (bad === 'notphoto.jpg') break;
    await button('Zahodit').click();
    await noDialog();
  }
  await page.getByLabel('Poznámka').fill('dva rohlíky');
  await write();
  await noDialog();
  const e = await untilTrue(async () => (await entries())[0]);
  assert.equal(e.analysis.note, 'dva rohlíky');
  assert.equal(e.analysis.photo, null);
  await camera('notphoto.jpg');
  await page.getByLabel('Poznámka').fill('s fotkou');
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vybrat jinou fotku').click()]);
  await ch.setFiles('photos/portrait.jpg');
  await page.locator('.capture-photo img').waitFor();
  await write();
  const w = await untilTrue(async () => (await entries()).find((e) => e.analysis.photo));
  assert.equal(w.analysis.note, 's fotkou');
});

await test('draft keeps the note and a text; removed after saving, discarding, logout', async () => {
  await camera('portrait.jpg');
  await page.locator('.capture-photo img').waitFor();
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
  await settled();
  await phone({ storageState: undefined }, async () => {});
  await page.goto(network.url + '/#/nastaveni');
  await page.reload();
  await button('Odhlásit').click();
  await page.getByText('Rozepsané jídlo se zahodí').waitFor();
  await top().getByRole('button', { name: 'Odhlásit' }).click();
  await page.getByLabel('Jméno').waitFor();
  assert.deepEqual(await drafts(), []);
  assert.equal(await page.getByText('Přihlášení vypršelo').count(), 0);
  await logInHere(page);
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('every waiting meal says why and can be deleted', async () => {
  await context.setOffline(true);
  for (const x of ['jedna', 'dva', 'tři']) {
    await openWords('Nové jídlo', x);
    await write();
    await noDialog();
  }
  await settled();
  assert.equal(await page.locator('.queued').count(), 3);
  await untilTrue(async () => (await page.getByText('Čeká na signál').count()) === 3);
  assert.equal(await page.locator('.queued').getByRole('button', { name: 'Smazat' }).count(), 3);
  await page.locator('.queued').filter({ hasText: 'dva' }).getByRole('button', { name: 'Smazat' }).click();
  await top().getByRole('button', { name: 'Smazat' }).click();
  await untilTrue(async () => (await page.locator('.queued').count()) === 2);
  await context.setOffline(false);
  await untilTrue(async () => (await entries()).length === 2);
  assert(!(await entries()).some((e) => e.analysis.note === 'dva'));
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
  await logInHere(page);
  await untilTrue(async () => (await entries()).length === 1);
});

await test('at least so much over the limit; the bar and no advice', async () => {
  await addPhotoEntry({
    date: day(0),
    time: '12:00',
    meal: 'lunch',
    title: 'Smažený sýr',
    pic: 4,
    items: [item('sýr', 300, 900, 20, 60, 60, 64)],
  });
  await settled();
  await api('POST', '/entries', { key: newKey(), date: day(0), time: '12:10', title: 'nic', items: [item('x', 1, 1, 0, 0, 0)] });
  const r = await addPhotoEntry({ date: day(0), time: '13:00', note: 'odmitni to' });
  await untilTrue(async () => (await entries()).find((e) => e.id === r.id).analysis.state === 'failed');
  await page.reload();
  await page.getByText('Dnes přes limit nejméně o').waitFor();
  await page.getByText('Samo se nedoplní').waitFor();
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
  await settled();
  assert(!(await top().innerText()).includes('fotk'));
  await top().getByRole('button', { name: 'Smazat' }).click();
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
    return await page.getByText('změny teď uložit nejde').isVisible();
  });
  await context.setOffline(false);
  await untilTrue(async () => (await page.getByText('změny teď uložit nejde').count()) === 0, 20000);
  await api('DELETE', '/entries/' + e.id);
  await untilTrue(async () => await page.getByText('Dnes ještě nic').isVisible(), 40000);
});

await test('unsaved limits ask; hung storage shows work', async () => {
  await link('Nastavení').click();
  await page.getByLabel('Na celý den').fill('33');
  await link('Zpět na den').click();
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
  await link('Zpět na den').click();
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
