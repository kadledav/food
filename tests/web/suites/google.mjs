// Logging in by Google next to the password: there and back, what goes wrong on
// the way, and whose meals the phone keeps meanwhile.

import assert from 'node:assert/strict';

import { authenticator } from '../lib/authenticator.mjs';
import { EVA, PETR, STRANGER, startGoogle } from '../lib/google.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { NAME, PASSWORD, start } from '../lib/world.mjs';

const google = await startGoogle();
const { page, context, network, servers, test, end, api, entries, settled, go, fresh, button, link, dialogButton, reads, text, logIn, logOut, openWords, newPhone } = await start({
  serviceWorkers: 'allow', google,
});
await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' });

const byGoogle = (where = page) => button('Přihlásit se přes Google', {}, where).click();
/** Picks an account on the page of Google. */
const choose = async ({ email }, where = page) => {
  await where.getByRole('heading', { name: 'Vyber účet' }).waitFor();
  await link(email, where).click();
};
/** The page of the own Google account, with Eva's linked. */
const linked = async () => {
  await go('/google');
  if ((await api('GET', '/google')).link === null) {
    await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
    await button('Připojit Google').click();
    await choose(EVA);
  }
  await reads(/Připojený\./);
};
const isIn = async (where = page) => {
  await where.locator('.left').waitFor();
  await settled(where);
};
const hasCleanAddress = async (where = page) => {
  assert.equal(new URL(where.url()).search, '');
  assert.equal(new URL(where.url()).pathname, '/');
};

await test('it is offered, and a stranger is told calmly', async () => {
  await logOut();
  await byGoogle();
  await choose(STRANGER);
  await reads(/Tenhle účet Googlu sem nemá přístup/);
  await hasCleanAddress();
  const [asked] = google.asked;
  assert.equal(asked.get('redirect_uri'), `${network.url}/google`);
  // The password works as before, and the sentence does not come back.
  await logIn();
  await isIn();
  await logOut();
  assert.doesNotMatch(await text(), /nemá přístup/);
  await logIn();
  await isIn();
});

await test('it is added in the settings with the password', async () => {
  await go('/nastaveni');
  await link('Nastavit Google').click();
  await reads(/Nepřipojený\./);
  await page.getByLabel('Heslo', { exact: true }).fill('neni to ono');
  await button('Připojit Google').click();
  await reads(/Tvoje heslo nesouhlasí/);
  await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
  await button('Připojit Google').click();
  await choose(EVA);
  await reads(/Připojený\. eva@example\.com, od \d+\. \d+\. \d{4}/);
  await reads(/Google je připojený/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/google');
  assert.equal(new URL(page.url()).search, '');
});

await test('then one tap and an account are enough', async () => {
  await logOut();
  await byGoogle();
  await choose(EVA);
  await isIn();
  await hasCleanAddress();
  await page.reload();
  await isIn();
});

await test('the way back of the browser breaks nothing', async () => {
  await page.goBack();
  await choose(EVA);
  await isIn();
  await reads(/nedokončilo|neplatí/, '#notice');
  await hasCleanAddress();
});

await test('whoever changes their mind may try again', async () => {
  await logOut();
  await byGoogle();
  await link('Zrušit').click();
  await reads(/Přihlášení přes Google se nedokončilo/);
  await byGoogle();
  await page.getByRole('heading', { name: 'Vyber účet' }).waitFor();
  // Back by the browser: the button must work again.
  await page.goBack();
  await byGoogle();
  await choose(EVA);
  await isIn();
});

await test('two windows end in one login', async () => {
  await logOut();
  const second = await context.newPage();
  await second.goto(network.url);
  await byGoogle();
  await byGoogle(second);
  await choose(EVA);
  await isIn();
  await choose(EVA, second);
  await isIn(second);
  await second.close();
  assert.equal((await api('GET', '/session')).user.name, NAME);
});

await test('when Google does not answer it is said, and the password works', async () => {
  await logOut();
  google.fails = 500;
  await byGoogle();
  await choose(EVA);
  await reads(/Google teď neodpovídá/);
  google.fails = null;
  // The app itself is not reached on the way back.
  network.rule('POST', /finish$/, 'cut', 9);
  await byGoogle();
  await choose(EVA);
  await reads(/Server neodpovídá/);
  network.clear();
  google.forge = (claims) => ({ ...claims, aud: 'nekdo-jiny' });
  await byGoogle();
  await choose(EVA);
  await reads(/Google přihlášení nepotvrdil/);
  google.forge = null;
  await logIn();
  await isIn();
});

await test('an administrator writes to an account whose Google opens it', async () => {
  await go('/ucty');
  const row = page.locator('.accounts > li', { hasText: 'petr' });
  await row.getByRole('button', { name: 'Google' }).click();
  await page.getByLabel('E-mail účtu Googlu').fill('Petr@Example.com');
  await dialogButton('Uložit').click();
  await page.getByLabel('Tvoje heslo').fill(PASSWORD);
  await dialogButton('Uložit').click();
  await until(async () => assert.match(await row.innerText(), /petr@example\.com \(ještě se nepřihlásil\)/));
});

await test('what waits in the phone waits for its owner', async () => {
  await fresh();
  network.down = true;
  await openWords('Nové jídlo', 'moje polévka');
  await button('Odhadnout', { exact: false }).or(button('Zapsat', { exact: false })).first().click();
  await page.getByText('Čeká na signál').first().waitFor();
  network.down = false;
  network.rule('POST', /analyse/, 'hold', 99);
  await logOut();
  await byGoogle();
  network.seen = [];
  await choose(PETR);
  await page.getByText('Hlídat tuk?').waitFor();
  await button('Pokračovat').click();
  await isIn();
  await sleep(6000);
  assert.doesNotMatch(await text(), /polévka/);
  assert.ok(!network.seen.some((one) => /analyse/.test(one)), network.seen.join());
  assert.equal((await entries()).length, 0);
  await logOut();
  network.clear();
  await byGoogle();
  await choose(EVA);
  await isIn();
  await until(async () => assert.equal((await entries()).length, 1));
});

await test('another person on a phone whose login has ended sees nothing of the first one', async () => {
  await api('POST', '/entries', { key: '00000000-0000-4000-8000-0000000000aa', date: day(), time: '00:01', meal: 'lunch', title: 'Jen pro Evu', items: [{ name: 'x', grams: 100, kcal: 100, protein: 1, carbs: 1, fat: 1, fat_high: 1, fiber: 1 }] });
  await fresh();
  assert.match(await text(), /Jen pro Evu/);
  // Two windows: one shows Eva's day, in the other one Petr logs in.
  const other = await context.newPage();
  await other.goto('about:blank');
  await context.clearCookies({ name: 'food_session' });
  await other.goto(network.url);
  await byGoogle(other);
  await choose(PETR, other);
  await isIn(other);
  assert.doesNotMatch(await text('#screen', other), /Jen pro Evu/);
  const keys = await other.evaluate(() => JSON.stringify(localStorage));
  assert.doesNotMatch(keys, /Jen pro Evu/);
  // The first window has found out that its login ended; opened again it is Petr's.
  await reads(/Přihlášení vypršelo/);
  assert.doesNotMatch(await text(), /Jen pro Evu/);
  await other.close();
  await page.reload();
  await isIn();
  assert.doesNotMatch(await text(), /Jen pro Evu/);
  await logOut();
  await logIn();
  await isIn();
});

await test('a new password shows whose Google opens the account', async () => {
  await go('/nastaveni');
  await reads(/Připojený: eva@example\.com, od \d/);
  await reads(/Účet otevře i Google eva@example\.com, od .* Nové heslo na tom nic nezmění/);
  const change = async (from, to) => {
    await page.getByLabel('Současné heslo').fill(from);
    await page.getByLabel('Nové heslo').fill(to);
    await button('Změnit heslo').click();
  };
  await change(PASSWORD, 'jine-heslo-1');
  await reads(/Heslo je změněné\./, '#notice');
  assert.equal((await api('GET', '/google')).link.used, true);
  await page.getByLabel('Odpojit tenhle Google').check();
  await change('jine-heslo-1', PASSWORD);
  await reads(/a Google odpojený/, '#notice');
  await reads(/Místo hesla jen vybereš/);
  assert.equal(await page.locator('#unlink-google').count(), 0);
  assert.equal((await api('GET', '/google')).link, null);
  // Without a signal the settings open as before.
  network.rule('GET', /\/google$/, 'cut', 9);
  await go('/');
  await go('/nastaveni');
  await reads(/Teď se nedá zjistit/);
  // Google may be linked for all anybody knows, so the form of the password says so.
  await reads(/Nepodařilo se zjistit, jestli je připojený Google/);
  network.clear();
  await button('Zjistit znovu').click();
  await reads(/Místo hesla jen vybereš/);
  assert.doesNotMatch(await text(), /Nepodařilo se zjistit/);
  assert.equal(await page.locator('#unlink-google').count(), 0);
  await go('/google');
  await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
  await button('Připojit Google').click();
  await choose(EVA);
  await reads(/Připojený\./);
  // Found out at the second try: the address and the switch are there again.
  network.rule('GET', /\/google$/, 'cut', 9);
  await go('/nastaveni');
  await reads(/Nepodařilo se zjistit, jestli je připojený Google/);
  network.clear();
  await button('Zjistit znovu').click();
  await reads(/Účet otevře i Google eva@example\.com/);
  await page.getByLabel('Odpojit tenhle Google').waitFor();
});

await test('with the second step a new password takes Google away only with a code', async () => {
  const { secret } = await api('POST', '/second-step', { password: PASSWORD });
  const codes = authenticator(secret);
  await api('POST', '/second-step/confirm', { code: await codes.next() });
  try {
    await go('/');
    await go('/nastaveni');
    await reads(/Zapnutý od \d+\. \d+\. \d{4}\. Po hesle/);
    const code = page.getByLabel('Kód', { exact: true });
    await page.getByLabel('Odpojit tenhle Google').waitFor();
    assert.equal(await code.count(), 0);
    await page.getByLabel('Odpojit tenhle Google').check();
    await code.waitFor();
    // Also when the window narrows, the switch does not touch the next field.
    const size = page.viewportSize();
    await page.setViewportSize({ width: 320, height: 640 });
    const [above, below] = await Promise.all([page.locator('#unlink-google'), page.locator('label[for="unlink-code"]')].map((one) => one.boundingBox()));
    assert.ok(below.y - above.y - above.height >= 8, `${above.y + above.height} ${below.y}`);
    await page.setViewportSize(size);
    await page.getByLabel('Odpojit tenhle Google').uncheck();
    assert.equal(await code.count(), 0);
    await page.getByLabel('Odpojit tenhle Google').check();
    await page.getByLabel('Současné heslo').fill(PASSWORD);
    await page.getByLabel('Nové heslo').fill('jine-heslo-1');
    await code.fill(await codes.next());
    await button('Změnit heslo').click();
    await reads(/a Google odpojený/, '#notice');
    assert.equal((await api('GET', '/google')).link, null);
    // The form is drawn anew only when the app has asked how it stands.
    await code.waitFor({ state: 'detached' });
  } finally {
    // As it was, for the next ones; refused when the password has not been changed yet.
    await api('PUT', '/password', { old: 'jine-heslo-1', new: PASSWORD }).catch(() => {});
    await api('POST', '/second-step/off', { password: PASSWORD, code: await codes.next() });
    await linked();
  }
});

await test('it is taken away with the password', async () => {
  const phone = await newPhone();
  const other = await phone.newPage();
  await other.goto(network.url);
  await byGoogle(other);
  await choose(EVA, other);
  await isIn(other);
  await go('/google');
  await page.locator('summary', { hasText: 'Odpojit Google' }).click();
  await reads(/klíče pro Zkratky v iPhonu i ke čtení se zruší\./);
  await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
  await button('Odpojit', { exact: true }).click();
  await reads(/Nepřipojený\./);
  await other.goto('about:blank');
  await other.goto(network.url);
  await byGoogle(other);
  await choose(EVA, other);
  await until(async () => assert.match(await text('#screen', other), /nemá přístup/));
  await phone.close();
});

await test('other devices are logged out from the settings', async () => {
  const phone = await newPhone();
  const other = await phone.newPage();
  await other.goto(network.url);
  await logIn(NAME, other);
  await isIn(other);
  await go('/nastaveni');
  await button('Odhlásit ostatní zařízení').click();
  await dialogButton('Odhlásit ostatní').click();
  await reads(/Ostatní zařízení jsou odhlášená/, '#notice');
  await other.reload();
  await other.locator('#username').waitFor();
  await page.reload();
  await reads(/Nastavení/);
  assert.equal((await api('GET', '/session')).state, 'in');
  await phone.close();
});

await test('keys for shortcuts end with the other devices only when asked', async () => {
  const keys = async () => (await api('GET', '/shortcut-keys')).length;
  await go('/nastaveni');
  await button('Odhlásit ostatní zařízení').click();
  await dialogButton('Nechat').waitFor();
  assert.equal(await page.locator('#end-keys').count(), 0, 'there is no key');
  await dialogButton('Nechat').click();
  await api('POST', '/shortcut-keys', { name: 'Telefon' });
  await button('Odhlásit ostatní zařízení').click();
  await dialogButton('Odhlásit ostatní').click();
  await reads(/Ostatní zařízení jsou odhlášená\./, '#notice');
  assert.equal(await keys(), 1);
  await button('Odhlásit ostatní zařízení').click();
  await page.getByLabel('Zrušit i klíče pro Zkratky v iPhonu').check();
  await dialogButton('Odhlásit ostatní').click();
  await reads(/klíče zrušené/, '#notice');
  assert.equal(await keys(), 0);
});

await test('nothing secret or personal is in the log', async () => {
  const log = servers.log();
  assert.match(log, /login by Google/);
  assert.doesNotMatch(log, /@example|zkusebni-tajemstvi|code=|state=/);
});

await test('with Google off on the server a link is still seen and taken away', async () => {
  await linked();
  await servers.restart({ FOOD_GOOGLE_CLIENT_ID: '', FOOD_GOOGLE_CLIENT_SECRET: '' });
  await page.reload();
  await go('/');
  await go('/nastaveni');
  await reads(/Připojený: eva@example\.com, od .* Teď tu přihlášení přes Google nefunguje/);
  await reads(/Účet otevře i Google eva@example\.com, .*až tu zase bude fungovat/);
  await link('Nastavit Google').click();
  await reads(/Přihlášení přes Google tu teď nefunguje/);
  await page.locator('summary', { hasText: 'Odpojit Google' }).click();
  await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
  await button('Odpojit', { exact: true }).click();
  await reads(/tu není zapnuté/);
  assert.equal(await page.locator('form').count(), 0);
  await go('/nastaveni');
  await settled();
  assert.doesNotMatch(await text(), /Google/);
});

await end();
google.stop();
