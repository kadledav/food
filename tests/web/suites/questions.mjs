// "Můžu tohle?": asking, eating what was asked about, the history.

import assert from 'node:assert/strict';

import { day, sleep, untilTrue } from '../lib/time.mjs';
import { newKey, start } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  entries,
  questions,
  photo,
  settled,
  fresh,
  button,
  link,
  dialogButton,
  choosePhoto,
  openWords,
  ask,
  eat,
  formButton,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

/** The photo goes at once, there is no form. */
const takeQuestionPhoto = async () => choosePhoto(await photo(), 'Můžu tohle?');
const askWithoutWaiting = (note) => ask(note, { isAwaited: false });

await test('photo, answer, nothing written; half a portion, undo, whole again', async () => {
  await takeQuestionPhoto();
  await page.locator('.advice').waitFor();
  assert.equal(await page.locator('dialog').count(), 0);
  assert.equal((await entries()).length, 0);
  assert.match(page.url(), /questions\/\d+$/);
  const q = (await questions())[0];
  await eat('půlka porce');
  await page.getByText('Zapsáno dnes').waitFor();
  let e = (await entries())[0];
  assert.equal(e.title, q.dishes[0].title);
  assert(Math.abs(e.items[0].grams - q.dishes[0].items[0].grams / 2) < 0.11);
  await page.getByText('půlka porce').waitFor();
  await link('Upravit').click();
  await page.locator('.portions').waitFor();
  assert.equal(await button('půlka porce').getAttribute('aria-pressed'), 'true');
  await page.goBack();
  await page.locator('.written').getByRole('button', { name: 'Smazat' }).click();
  await dialogButton('Smazat').click();
  await button('Dám si tohle').waitFor();
  assert.equal((await entries()).length, 0);
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  assert.equal((await entries()).length, 1);
  await page.reload();
  await page.getByText('Zapsáno dnes').waitFor();
  assert.equal(await button('Zkusit přesněji').count(), 0);
});

await test('double taps ask once and write once', async () => {
  await openWords('Můžu tohle?', 'abc');
  await button('Zjistit').dblclick();
  await page.locator('.advice').waitFor();
  await settled();
  assert.equal((await questions()).length, 1);
  await button('Dám si tohle').dblclick();
  await button('celá porce').dblclick();
  await page.getByText('Zapsáno dnes').waitFor();
  await settled();
  assert.equal((await entries()).length, 1);
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('an old question says so', async () => {
  await askWithoutWaiting('abc');
  await page.locator('.advice').waitFor();
  await page.evaluate(() => {
    const k = Object.keys(localStorage).find((k) => k.endsWith('.asked'));
    const l = JSON.parse(localStorage[k]);
    l[0].at -= 3 * 36e5;
    localStorage[k] = JSON.stringify(l);
  });
  await page.reload();
  await page.getByText('k tomuhle okamžiku').waitFor();
});

await test('a note is added to the answer about a photo', async () => {
  await takeQuestionPhoto();
  await page.locator('.advice').waitFor();
  await page.getByRole('heading', { name: 'Nesedí to, nebo chceš něco dodat?' }).waitFor();
  await page.getByLabel('Poznámka pro rozbor').fill('s tatarkou');
  await button('Zkusit přesněji').click();
  await untilTrue(async () => (await questions())[0].analysis.note === 's tatarkou');
  assert.equal((await questions()).length, 1);
});

await test('a photo that cannot be read gets the form, which says why', async () => {
  await choosePhoto({ name: 'x.jpg', mimeType: 'image/jpeg', buffer: Buffer.from('nic') }, 'Můžu tohle?');
  await button('Vybrat jinou fotku').waitFor();
  assert.equal((await questions()).length, 0);
});

await test('more precise with another note; failure and another try', async () => {
  await askWithoutWaiting('abc');
  await page.locator('.advice').waitFor();
  await page.getByLabel('Poznámka pro rozbor').fill('dlouhy listek');
  await button('Zkusit přesněji').click();
  await page.getByText('Zjišťuje se znovu').waitFor();
  assert.equal(await button('Dám si tohle').count(), 0);
  await page.locator('.dishes').waitFor();
  const q = (await questions())[0];
  assert.equal(q.dishes.length, 20);
  assert.equal(q.analysis.note, 'dlouhy listek');
  assert(q.analysis.precise);
  await fresh();
  await askWithoutWaiting('odmitni to');
  await page.locator('#screen').getByText('Bez odpovědi.').waitFor();
  await page.getByLabel('Poznámka pro rozbor').fill('rajská');
  await button('Zkusit znovu').click();
  await page.locator('.advice').waitFor();
});

await test('history: deleting, older pages', async () => {
  const buf = (n) => {
    const m = Buffer.from(JSON.stringify({ key: newKey(), note: n }));
    return context.request.post(`${network.url}/api/queries?meta=${m.length}&thumb=0`, {
      data: m,
      headers: { 'content-type': 'application/octet-stream' },
    });
  };
  for (let i = 0; i < 23; i++) {
    const r = await buf('dotaz ' + 'x'.repeat(i));
    assert(r.ok(), await r.text());
  }
  await button('Jinak').click();
  await link('Minulé dotazy').click();
  await page.locator('.past').nth(19).waitFor();
  assert.equal(await page.locator('.past').count(), 20);
  await button('Starší dotazy').click();
  await page.locator('.past').nth(22).waitFor();
  assert.equal(await button('Starší dotazy').count(), 0);
  await page.evaluate(() => scrollTo(0, 0));
  await page.locator('.past-remove').first().click();
  await button('Smazat', { exact: true }).click();
  await untilTrue(async () => (await page.locator('.past').count()) === 22);
  assert.equal((await questions())[0].analysis.note.length, 'dotaz '.length + 21);
  await page.locator('.past').first().click();
  await page.locator('.advice').waitFor();
  await button('Smazat dotaz').click();
  await button('Smazat', { exact: true }).click();
  await page.locator('.left').waitFor();
});

await test('draft of a question survives a reload; discarding', async () => {
  await openWords('Můžu tohle?', 'abc');
  await settled();
  await page.reload();
  await button('Zjistit').waitFor();
  await button('Zrušit').click();
  await page.getByText('Dotaz se neodešle').waitFor();
  await dialogButton('Zahodit').click();
  await settled();
  await page.reload();
  await page.locator('.left').waitFor();
  await settled();
  assert.equal(await page.locator('dialog').count(), 0);
  assert.equal((await questions()).length, 0);
});

await test('gallery and text for a meal behind Jinak', async () => {
  await button('Jinak').click();
  const [ch] = await Promise.all([
    page.waitForEvent('filechooser'),
    page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }).click(),
  ]);
  await ch.setFiles(await photo({ width: 240, height: 320 }));
  await button('Zapsat', { exact: true }).click();
  await untilTrue(async () => (await entries()).length === 1);
  await button('Jinak').click();
  const [c2] = await Promise.all([
    page.waitForEvent('filechooser'),
    page.getByRole('group', { name: 'Můžu tohle?' }).getByRole('button', { name: 'Galerie' }).click(),
  ]);
  await c2.setFiles(await photo({ width: 240, height: 320 }));
  await page.locator('.advice').waitFor();
  assert.equal((await entries()).length, 1);
});

await test('diet off: values without verdicts', async () => {
  const set = async (on, x) => {
    const n = await api('GET', '/profile');
    await api('PUT', '/profile', { revision: n.revision, profile: { ...n.profile, diet: { ...n.profile.diet, enabled: on } } });
  };
  await set(false);
  await fresh();
  await askWithoutWaiting('listek');
  await page.locator('.dishes').waitFor();
  await page.locator('.dish-row').first().click();
  assert.equal(await page.locator('.answer .verdict').count(), 0);
  await fresh();
  await askWithoutWaiting('abc');
  await page.locator('.answer-energy').waitFor();
  assert.equal(await page.locator('.advice, .butter').count(), 0);
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  await set(true);
});

await test('a draft of 0.1.0 is written at the first tap', async () => {
  const n = (await api('GET', '/days/' + day())).entries.length;
  await page.goto(network.url + '/#/');
  await page.evaluate(async (d) => {
    const s = await (await import('/js/api.js')).session();
    const g = document.createElement('canvas');
    g.width = g.height = 200;
    g.getContext('2d').fillRect(0, 0, 99, 99);
    const u = await (await new Promise((r) => g.toBlob(r, 'image/jpeg'))).arrayBuffer();
    await (
      await import('/js/device.js')
    ).storeJob({
      key: crypto.randomUUID(),
      user: s.user.id,
      state: 'draft',
      created: Date.now() - 6e5,
      note: '',
      moment: { date: d },
      problem: null,
      small: u,
      large: u,
    });
  }, day());
  await page.reload();
  await page.locator('.capture').waitFor();
  await settled();
  await formButton('Zapsat').click();
  await page.locator('.capture').waitFor({ state: 'detached' });
  await sleep(2500);
  assert.equal((await api('GET', '/days/' + day())).entries.length, n + 1);
});

await end();
