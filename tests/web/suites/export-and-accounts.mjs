// Export of the diary, accounts, and what another person sees.

import assert from 'node:assert/strict';
import fs from 'node:fs';

import { day, sleep } from '../lib/time.mjs';
import { PASSWORD, item, start } from '../lib/world.mjs';

const { browser, page, network, test, end, api, addEntry, settled, go, button, link, dialogButton, text } = await start({
  phone: { acceptDownloads: true },
});

await addEntry(0, '12:00', 'lunch', 'Kuře s rýží', [item('kuře', 300, 500, 40, 50, 8, 10)]);
await api('PUT', `/weights/${day()}`, { kg: 70 });

await test('export: a file with the chosen days', async () => {
  await go('/settings');
  await page.evaluate(() => {
    navigator.canShare = undefined;
  });
  for (const [name, end] of [
    ['Tabulka (CSV)', '.csv'],
    ['JSON', '.json'],
  ]) {
    const [d] = await Promise.all([page.waitForEvent('download', { timeout: 8000 }), button(name).click()]);
    assert.ok(d.suggestedFilename().endsWith(end), d.suggestedFilename());
    const x = fs.readFileSync(await d.path());
    if (end === '.csv') assert.equal(x.subarray(0, 3).toString('hex'), 'efbbbf');
    assert.ok(x.toString().includes('Kuře s rýží'));
  }
});

await test('export: the share sheet, and one more tap when it took long', async () => {
  await page.evaluate(() => {
    window.shared = [];
    let first = true;
    navigator.canShare = () => true;
    navigator.share = async ({ files }) => {
      if (first) {
        first = false;
        throw new DOMException('x', 'NotAllowedError');
      }
      window.shared.push([files[0].name, files[0].type, files[0].size]);
    };
  });
  await button('Tabulka (CSV)').click();
  await button('Soubor je připravený, uložit').click();
  await settled();
  const x = await page.evaluate(() => window.shared);
  assert.equal(x.length, 1);
  assert.equal(x[0][1], 'text/csv');
  await page.locator('#export-from').fill(day());
  await page.locator('#export-to').fill(day(-2));
  await button('JSON').click();
  await page.getByText('první musí být dřív').waitFor();
});

await test('accounts: add, new password, block, unblock', async () => {
  await go('/settings');
  await link('Spravovat účty').click();
  const add = async (n, pw) => {
    await button('Přidat účet').first().click();
    // The rule is there before anything is refused.
    await page.getByText('Aspoň 12 znaků').waitFor();
    await page.locator('#account-name').fill(n);
    await page.locator('#account-password').fill(pw);
    await dialogButton('Přidat účet').click();
  };
  await add('Petr', 'heslo-pro-petra');
  await page.locator('.accounts li', { hasText: 'Petr' }).waitFor();
  await add('Petr', 'heslo-pro-petra');
  await page.locator('dialog .error').waitFor();
  await button('Zrušit').click();
  await add('Jana', 'heslo1234567');
  await page.locator('dialog .error', { hasText: 'uhodne' }).waitFor();
  await button('Zrušit').click();
  assert.equal(await page.locator('.accounts li', { hasText: 'eva' }).getByRole('button').count(), 0);
  const row = page.locator('.accounts li', { hasText: 'Petr' });
  await row.getByRole('button', { name: 'Nové heslo' }).click();
  await page.locator('#reset-password').fill('jine-heslo-1');
  // A phone left open is not enough.
  const own = page.getByLabel('Tvoje heslo', { exact: true });
  await own.fill('neni to ono');
  await button('Nastavit heslo').click();
  await page.locator('dialog .error', { hasText: 'Tvoje heslo nesouhlasí' }).waitFor();
  await own.fill(PASSWORD);
  await button('Nastavit heslo').click();
  await sleep(500);
  const login = async (pw) => {
    const x = await browser.newContext();
    const r = await x.request.post(network.url + '/api/login', { data: { name: 'Petr', password: pw } });
    await x.close();
    return r.status();
  };
  assert.notEqual(await login('heslo-pro-petra'), 204);
  assert.equal(await login('jine-heslo-1'), 204);
  await row.getByRole('button', { name: 'Zablokovat' }).click();
  await dialogButton('Zablokovat').click();
  await row.getByText('zablokovaný').waitFor();
  assert.notEqual(await login('jine-heslo-1'), 204);
  await row.getByRole('button', { name: 'Odblokovat' }).click();
  await settled();
  assert.equal(await login('jine-heslo-1'), 204);
});

await test('another person: no accounts, nothing of the first one', async () => {
  await go('/settings');
  await button('Odhlásit', { exact: true }).click();
  await settled();
  const d = page.locator('dialog');
  if (await d.count()) await d.getByRole('button', { name: 'Odhlásit' }).click();
  await page.locator('#username').fill('Petr');
  await page.locator('#password').fill('jine-heslo-1');
  network.rule('POST', /login/, 'limit');
  await button('Přihlásit').click();
  await page.getByText('Moc požadavků najednou. Počkej minutu').waitFor();
  await button('Přihlásit').click();
  await page.getByText('Hlídat tuk?').waitFor();
  await button('Pokračovat').click();
  await page.locator('.day').waitFor();
  assert.equal(await page.locator('.left-energy').count(), 0);
  network.down = true;
  await page.evaluate(() => {
    location.hash = '#/overview';
  });
  await page.getByText('Tohle období telefon nezná').waitFor();
  const x = await text('.overview');
  assert.ok(!/Oběd|70|Polévka/.test(x), x);
  network.down = false;
  await go('/settings');
  assert.equal(await link('Spravovat účty').count(), 0);
  await go('/accounts');
  await page.getByText('Účty spravuje jen správce.').waitFor();
});

await end();
