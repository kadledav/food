// Google as the only way in: no passwords anywhere, an administrator proves who
// it is by a way to Google, and the first account is made by the code of the log.

import assert from 'node:assert/strict';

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
  await go('/nastaveni');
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
  await go('/nastaveni');
  await until(async () => assert.doesNotMatch(await text(), /heslo|Druhý krok/i));
  await reads(/Připojený: eva@example\.com, od/);
  await link('O připojeném účtu').click();
  await reads(/Připojený\. eva@example\.com/);
  assert.equal(await page.locator('form').count(), 0);
  // Nothing that the server would refuse, and no advice that cannot be followed.
  assert.doesNotMatch(await text(), /heslo si|změň si heslo/);
  await reads(/příkazem food google/);
  await go('/zkratky');
  await page.locator('summary', { hasText: 'Když to nefunguje' }).click();
  await reads(/Zruší ho i výměna účtu Googlu/);
  assert.doesNotMatch(await text(), /změna hesla/);
  for (const [state, words] of [['off', /Vypnutý\. .*zapnout už nejde/], ['started', /Vypnutý\./], ['on', /Zapnutý\. .*potvrzuješ změny účtů/]]) {
    network.rewrite = (path) => (path === '/api/second-step' ? JSON.stringify({ state, recovery_left: 8, recovery_set: 1, recovery_seen: true }) : null);
    await go('/');
    await go('/druhy-krok');
    await reads(words);
    assert.equal(await page.locator('form, details').count(), 0, state);
    assert.doesNotMatch(await text(), /reset-password|po hesle/i);
  }
  network.rewrite = null;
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
  await go('/ucty');
  await button('Přidat účet').click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(STRANGER);
  await reads(/jiný účet Googlu/, '#notice');
  await go('/ucty');
  await button('Přidat účet').click();
  await dialogButton('Potvrdit přes Google').click();
  await choose(EVA);
  await reads(/Potvrzeno na 5 minut/, '#notice');
  assert.equal(new URL(page.url()).hash, '#/ucty');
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
  await go('/ucty');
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
