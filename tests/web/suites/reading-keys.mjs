// Keys with which a program reads the diary: who makes one, what the screen
// says about it, and when it ends.

import assert from 'node:assert/strict';

import { authenticator } from '../lib/authenticator.mjs';
import { engine, item, PASSWORD, start } from '../lib/world.mjs';

const {
  context, page, network, test, end, log, api, settled, go, goAnew, button, link, dialogButton, text, reads, noDialog, onAnotherPhone,
} = await start();
if (engine === 'chromium') await context.grantPermissions(['clipboard-read', 'clipboard-write']);

const DAY = 24 * 3600;
const keys = () => api('GET', '/reading-keys');
const forgetKeys = async () => { for (const { id } of await keys()) await api('DELETE', `/reading-keys/${id}`); };
/** What a program gets for a key. */
const read = (secret) => fetch(`${network.url}/api/read/entries?from=2026-03-01&to=2026-03-31`, { headers: { authorization: `Bearer ${secret}` } });
const secret = page.locator('.secret');
const password = page.getByLabel('Heslo', { exact: true });
const make = async () => {
  const more = page.getByText('Další klíč');
  if (await more.count()) await more.click();
  await password.fill(PASSWORD);
  await button('Vytvořit klíč').click();
  await secret.waitFor();
  return secret.textContent();
};

await test('a key is made with the password, shown once and reads the meals', async () => {
  await api('POST', '/entries', { key: 'reading-0001', date: '2026-03-10', time: '12:00', items: [item('rýže', 100, 130, 3, 28, 0.3)] });
  await go('/settings');
  await link('Klíč ke čtení').click();
  await page.getByRole('heading', { name: 'Přístup ke čtení', level: 1 }).waitFor();
  await reads(/Kdo klíč má, přečte to všechno taky\./);
  await reads(/Váhu, pas, potíže ani profil nepřečte/);
  assert.equal(await page.getByLabel('Název klíče').inputValue(), 'Počítač');
  assert.equal(await page.getByLabel('30 dní').isChecked(), true);
  const key = await make();
  assert.match(key, /^[0-9a-f]{64}$/);
  await reads(/Zkopíruj si ho hned, podruhé už ho neuvidíš\./);
  assert.match(await text('.own-keys'), /^Počítač \| Platí do \d+\. \d+\. \d{4}\. Nepoužitý, vytvořený dnes /);
  const [{ created, ends }] = await keys();
  assert.equal(ends - created, 30 * DAY);
  const answer = await read(key);
  assert.equal(answer.status, 200);
  assert.deepEqual((await answer.json()).entries.map(({ title }) => title), ['rýže']);

  await button('Zkopírovat klíč').click();
  await reads(/Klíč je zkopírovaný\./, '#notice');
  await link('Zpět').click();
  await link('Klíč ke čtení').click();
  await reads(/Naposledy použitý dnes /, '.own-keys');
  assert.equal(await secret.count(), 0);
  assert.ok(!log().includes(key), 'the log of the server');
});

await test('a wrong password makes nothing, and the time is chosen', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  await password.fill('neni to ono');
  await page.getByText('7 dní').click();
  await button('Vytvořit klíč').click();
  await page.getByText('Tvoje heslo nesouhlasí.').waitFor();
  assert.deepEqual(await keys(), []);
  assert.equal(await page.getByLabel('7 dní').isChecked(), true, 'what was chosen stays');
  await make();
  const [{ created, ends }] = await keys();
  assert.equal(ends - created, 7 * DAY);
});

await test('deleting asks first and ends it at once', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  const key = await make();
  await button('Zrušit klíč „Počítač“').click();
  await page.getByText('Program s ním hned přestane číst.').waitFor();
  await dialogButton('Zrušit klíč').click();
  await reads(/Klíč „Počítač“ je zrušený\./, '#notice');
  assert.equal((await read(key)).status, 401);
  assert.equal(await secret.count(), 0);
});

await test('leaving a key that is not copied asks first', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  await make();
  await link('Zpět').click();
  await page.getByText('Klíč ještě nemáš zkopírovaný').waitFor();
  await dialogButton('Odejít').click();
  await noDialog();
  await page.getByRole('heading', { name: 'Nastavení' }).waitFor();
});

await test('logging out the others offers to end it', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  const key = await make();
  await button('Zkopírovat klíč').click();
  await link('Zpět').click();
  await button('Odhlásit ostatní zařízení').click();
  await page.getByLabel('Zrušit i klíče pro Zkratky v iPhonu a ke čtení').check();
  await dialogButton('Odhlásit ostatní').click();
  await reads(/klíče zrušené/, '#notice');
  assert.equal((await read(key)).status, 401);
});

await test('a lost answer leaves no key that nobody has seen', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  network.rule('POST', /reading-keys/, 'lose', 100);
  await password.fill(PASSWORD);
  await button('Vytvořit klíč').click();
  await page.getByText('Server neodpovídá').waitFor();
  assert.ok((await keys()).length > 0, 'the server has made it');
  network.clear();
  await button('Vytvořit klíč').click();
  await secret.waitFor();
  await settled();
  assert.equal((await keys()).length, 1);
  assert.equal((await read(await secret.textContent())).status, 200);
});

await test('with the second step on it asks for a code too, also when that was turned on meanwhile', async () => {
  await forgetKeys();
  await goAnew('/reading-keys');
  await password.waitFor();
  const { secret: shared } = await api('POST', '/second-step', { password: PASSWORD });
  const app = authenticator(shared);
  const { recovery } = await api('POST', '/second-step/confirm', { code: await app.next() });
  await password.fill(PASSWORD);
  await button('Vytvořit klíč').click();
  await page.getByText('Doplň ještě kód druhého kroku.').waitFor();
  const code = page.getByLabel('Kód', { exact: true });
  await code.fill('ABCD-EFGH-IJKL-MNOP');
  await button('Vytvořit klíč').click();
  await page.getByText('Kód nesouhlasí').waitFor();
  assert.deepEqual(await keys(), []);
  await code.fill(recovery[0]);
  await button('Vytvořit klíč').click();
  await secret.waitFor();
  assert.equal((await keys()).length, 1);
  // From the beginning the next time.
  await button('Zkopírovat klíč').click();
  await goAnew('/reading-keys');
  await page.getByText('Další klíč').click();
  await code.waitFor();
  await api('POST', '/second-step/off', { password: PASSWORD, code: recovery[1] });
});

await test('320 px and 210 %: nothing sticks out', async () => {
  await forgetKeys();
  for (const size of ['106.25%', '210%']) {
    await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (other) => {
      await other.goto(`${network.url}/#/reading-keys`);
      const more = other.getByText('Další klíč');
      await other.getByRole('heading', { name: 'Klíč', exact: true }).waitFor();
      if (await more.count()) await more.click();
      await other.getByLabel('Heslo', { exact: true }).fill(PASSWORD);
      await button('Vytvořit klíč', {}, other).click();
      await other.locator('.secret').waitFor();
      await settled(other);
      const wide = await other.evaluate(() => [...document.querySelectorAll('main *')]
        .filter((one) => !one.closest('.visually-hidden') && (one.getBoundingClientRect().right > innerWidth + 1 || one.scrollWidth > one.clientWidth + 1 && one.tagName === 'BUTTON'))
        .map((one) => `${one.tagName}.${one.className}`));
      assert.deepEqual(wide, [], size);
      assert.equal(await other.evaluate(() => document.documentElement.scrollWidth), 320);
    }, (other) => other.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', `font-size: ${size}`).replace('font: -apple-system-body;', '') });
    }));
  }
});

await end();
