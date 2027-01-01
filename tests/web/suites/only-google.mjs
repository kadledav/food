// Google as the only way in: no passwords anywhere, an administrator proves who
// it is by a way to Google, and the first account is made by the code of the log.

import assert from 'node:assert/strict';

import { authenticator } from '../lib/authenticator.mjs';
import { EVA, PETR, STRANGER, startGoogle } from '../lib/google.mjs';
import { startNetwork } from '../lib/network.mjs';
import { startServers } from '../lib/servers.mjs';
import { until } from '../lib/time.mjs';
import { NAME, PASSWORD, start } from '../lib/world.mjs';

const google = await startGoogle();
const { page, network, servers, test, end, api, settled, go, button, link, dialogButton, reads, text, logIn, newPhone } = await start({
  serviceWorkers: 'allow', google,
});
const only = () => servers.restart({ FOOD_LOGIN: 'google' });

const byGoogle = (where = page) => button('Přihlásit se přes Google', {}, where).click();
const choose = async ({ email }, where = page) => {
  await where.getByRole('heading', { name: 'Vyber účet' }).waitFor();
  await link(email, where).click();
};
const leave = async () => {
  await go('/settings');
  await button('Odhlásit', { exact: true }).click();
  await button('Přihlásit se přes Google').waitFor();
};
const isIn = async (where = page) => {
  await where.locator('.left').waitFor();
  await settled(where);
};

await test('nobody is left outside without a word', async () => {
  await only();
  const phone = await newPhone();
  const other = await phone.newPage();
  await other.goto(network.url);
  await button('Přihlásit se přes Google', {}, other).waitFor();
  assert.match(await text('#screen', other), /nepřihlásil žádný správce/);
  assert.equal(await other.locator('input').count(), 0);
  await phone.close();
  assert.match(servers.log(), /NO ADMINISTRATOR HAS LOGGED IN BY GOOGLE.*food google NAME E-MAIL/);
});

await test('a login by a password ends, and there is no password to change', async () => {
  // The start without passwords has ended the login by one.
  await servers.restart();
  await page.reload();
  await logIn();
  await isIn();
  await go('/google');
  await page.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
  await button('Připojit Google').click();
  await choose(EVA);
  await reads(/Připojený\./);
  await only();
  await page.reload();
  await reads(/Přihlášení vypršelo/);
  await byGoogle();
  await choose(EVA);
  await isIn();
  await go('/settings');
  await until(async () => assert.doesNotMatch(await text(), /heslo|Po hesle/i));
  await reads(/Připojený: eva@example\.com, od/);
  await link('O připojeném účtu').click();
  await reads(/Připojený\. eva@example\.com/);
  assert.equal(await page.locator('form').count(), 0);
  // Nothing that the server would refuse, and no advice that cannot be followed.
  assert.doesNotMatch(await text(), /heslo si|změň si heslo/);
  await reads(/příkazem food google/);
  await go('/shortcuts');
  await page.locator('summary', { hasText: 'Když to nefunguje' }).click();
  await reads(/Zruší ho i výměna účtu Googlu/);
  assert.doesNotMatch(await text(), /změna hesla/);
});

await test('the login is only one button', async () => {
  await leave();
  assert.equal(await page.locator('input').count(), 0);
  assert.doesNotMatch(await text(), /žádný správce/);
  await byGoogle();
  await choose(EVA);
  await isIn();
});

await test('an administrator goes to Google before letting somebody in', async () => {
  await go('/accounts');
  await button('Přidat účet').click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(STRANGER);
  await reads(/jiný účet Googlu/, '#notice');
  await go('/accounts');
  await button('Přidat účet').click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno na 5 minut/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/accounts');
  await button('Přidat účet').click();
  await page.getByLabel('Jméno').fill('petr');
  await page.getByLabel('E-mail účtu Googlu').fill('petr@example.com');
  await dialogButton('Přidat účet').click();
  await reads(/petr \| Google: petr@example\.com \(ještě se nepřihlásil\)/);

  const phone = await newPhone();
  const other = await phone.newPage();
  await other.goto(network.url);
  await byGoogle(other);
  await choose(PETR, other);
  await other.getByText('Hlídat tuk?').waitFor();
  await phone.close();
});

await test('a proof that has ended is asked for again', async () => {
  await only();
  network.rewrite = (path, body) => (path === '/api/google' ? JSON.stringify({ ...JSON.parse(body), proved: 300 }) : null);
  await go('/');
  await go('/accounts');
  const row = page.locator('.accounts > li', { hasText: 'petr' });
  // The list is drawn only after that answer.
  await row.waitFor();
  network.rewrite = null;
  await row.getByRole('button', { name: 'Google' }).click();
  await dialogButton('Odebrat, ať se nepřihlásí').click();
  await reads(/už vypršelo/, 'dialog');
  await dialogButton('Zrušit').click();
  await row.getByRole('button', { name: 'Google' }).click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');
  await row.getByRole('button', { name: 'Google' }).click();
  await dialogButton('Odebrat, ať se nepřihlásí').click();
  await reads(/petr \| Bez Googlu, nepřihlásí se/);
  assert.equal((await api('GET', '/users')).find(({ name }) => name === 'petr').google, null);
});

await test('a key for reading is made after Google proves who it is', async () => {
  // The proof of before does not outlive the start of the app.
  await only();
  await go('/');
  await go('/reading-keys');
  await page.getByRole('heading', { name: 'Přístup ke čtení' }).waitFor();
  assert.equal(await button('Vytvořit klíč').count(), 0);
  await button('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/reading-keys');
  assert.equal(await page.locator('input[type=password]').count(), 0);
  // It ends while the screen is open, not while it is still being read.
  await button('Vytvořit klíč').waitFor();
  await only();
  await button('Vytvořit klíč').click();
  await reads(/už vypršelo/, '#notice');
  await button('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');
  await button('Vytvořit klíč').click();
  await page.locator('.secret').waitFor();
  assert.equal((await api('GET', '/reading-keys')).length, 1);
  await button('Skrýt').click();
  await dialogButton('Odejít').click();
});

await test('an administrator turns the second step on after Google, and off with a code', async () => {
  // The proof of before does not outlive the start of the app.
  await only();
  await go('/');
  await go('/accounts');
  await reads(/zapni si druhý krok/);
  await link('druhý krok').click();
  await reads(/Vypnutý\. .*Jako správci ti to doporučujeme.*Při přihlášení přes Google se na kód neptá/);
  assert.equal(await button('Zapnout').count(), 0);
  await button('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/second-step');
  await button('Zapnout').click();
  await page.locator('code.secret').waitFor({ state: 'attached' });
  const app = authenticator((await page.locator('code.secret').textContent()).trim());
  await page.getByLabel('Kód z aplikace').fill(await app.next());
  await page.locator('.recovery').waitFor();
  await reads(/jednou nahradí kód z aplikace/);
  const [recovery] = (await page.locator('.recovery').textContent()).split('\n');
  await button('Hotovo').click();
  await reads(/druhý krok nevypneš/, 'dialog');
  await dialogButton('Mám').click();
  await reads(/Zapnutý od \d+\. \d+\. \d{4}\. Ke správě účtů chce aplikace kód/);
  assert.doesNotMatch(await text(), /hesl[oa]/i);

  // The proof ends while the screen is open: it is offered again.
  await only();
  await page.locator('summary', { hasText: 'Vypnout druhý krok' }).click();
  await page.locator('#off-code').fill(recovery);
  await button('Vypnout', { exact: true }).click();
  await reads(/už vypršelo/, '#notice');
  await button('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');

  // A login does not ask for it, the accounts do and no longer offer it.
  await leave();
  await byGoogle();
  await choose(EVA);
  await isIn();
  await go('/settings');
  await reads(/Zapnutý od \d+\. \d+\. \d{4}\. Při přihlášení přes Google se na kód aplikace neptá/);
  await go('/accounts');
  await button('Přidat účet').click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/accounts');
  assert.doesNotMatch(await text(), /zapni si/);
  await button('Přidat účet').click();
  await page.getByLabel('Kód', { exact: true }).waitFor();
  await dialogButton('Zrušit').click();

  await go('/second-step');
  await page.locator('summary', { hasText: 'Vypnout druhý krok' }).click();
  assert.equal(await page.locator('input[type=password]').count(), 0);
  await page.locator('#off-code').fill(recovery);
  await button('Vypnout', { exact: true }).click();
  await reads(/Vypnutý\./);
  assert.equal((await api('GET', '/second-step')).state, 'off');
});

await test('the first administrator has the code of the log and Google', async () => {
  const empty = await startServers({ analysisDelay: 0.1, productsAreOn: false, google, login: 'google' });
  const way = await startNetwork(empty.port);
  const phone = await newPhone();
  try {
    const first = await phone.newPage();
    await first.goto(way.url);
    await first.getByLabel('Kód').fill('neni to on');
    await first.getByLabel('Jméno').fill(NAME);
    assert.equal(await first.getByLabel('Heslo').count(), 0);
    await button('Pokračovat přes Google', {}, first).click();
    await until(async () => assert.match(await text('#screen', first), /Kód nesouhlasí/));
    await first.getByLabel('Kód').fill(empty.setupCode);
    await button('Pokračovat přes Google', {}, first).click();
    await link('Zrušit', first).click();
    await until(async () => assert.match(await text('#screen', first), /nedokončilo/));
    await first.getByLabel('Kód').fill(empty.setupCode);
    await first.getByLabel('Jméno').fill(NAME);
    await button('Pokračovat přes Google', {}, first).click();
    await choose(EVA, first);
    await first.getByText('Hlídat tuk?').waitFor();
  } finally {
    await phone.close();
    way.close();
    await empty.stop();
  }
});

await end();
google.stop();
