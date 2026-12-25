// What the analyses cost, how many of them an account may have, and what the
// screens look like without any.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { PASSWORD, item, start } from '../lib/world.mjs';

const { page, network, newPhone, logInFirstTime, test, end, api, addEntry, addPhotoEntry, analysed, settled, go, button, link, dialogButton, text, reads } = await start({ dailyAnalyses: 30 });

await addEntry(0, '12:00', 'lunch', 'Kuře s rýží', [item('kuře', 300, 500, 40, 50, 8, 10)]);
await addEntry(-60, '12:00', 'lunch', 'Kuře s rýží', [item('kuře', 300, 500, 40, 50, 8, 10)]);
for (const note of ['polévka', 'rohlík', 'odmitni']) await analysed((await addPhotoEntry({ note })).id);
await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' });

/** Another phone with petr logged in. */
const asPetr = async (body) => {
  const phone = await newPhone();
  try {
    const other = await phone.newPage();
    await other.goto(network.url);
    await logInFirstTime('petr', other);
    await body(other);
  } finally {
    await phone.close();
  }
};

await test('the own use: today, this week and back', async () => {
  await go('/nastaveni');
  await link('Zobrazit spotřebu').click();
  await reads(/Dnes \| 3 ze 30 rozborů/);
  const said = await text();
  assert.match(said, /Tento týden \| méně než 0,01 \$ \| 3 rozbory \(1 se nepovedl\)/);
  assert.match(said, /Správci se ukazují jen tahle čísla/);
  assert.match(await text('.spending'), /^Tento týden \| méně než 0,01 \$ \| 1 den, 4 jídla, 3 rozbory \(1 se nepovedl\)/);
  await page.getByText('Měsíce').click();
  const months = await text('.spending');
  assert.match(months, /^Tento měsíc/);
  // Before the calls were counted there are only meals.
  assert.match(months, /1 den, 1 jídlo$/);
});

await test('older weeks come when asked for, with the focus on them', async () => {
  await go('/spotreba');
  assert.equal(await page.locator('.spending li').count(), 6);
  await button('Zobrazit starší').click();
  assert.ok(await page.locator('.spending li').count() >= 9);
  assert.equal(await page.evaluate(() => [...document.querySelectorAll('.spending li')].indexOf(document.activeElement)), 6);
});

await test('accounts: this week in numbers, more behind them, never what was eaten', async () => {
  await go('/ucty');
  const eva = page.locator('.accounts li', { hasText: 'eva' });
  await eva.getByText('Naposledy dnes').waitFor();
  const list = await text('.accounts');
  assert.match(list, /Naposledy dnes ?\|? ?méně než 0,01 \$ \| Tento týden: 1 den, 4 jídla, 3 rozbory \(1 se nepovedl\)/);
  assert.match(list, /petr \| .*nepoužitý/);
  assert.match(await text(), /Databáze má .*MB, z toho fotky/);
  assert.ok(!/Kuře|polévka|rohlík/i.test(await text()));
  await eva.getByRole('link').click();
  await page.getByRole('heading', { name: 'eva' }).waitFor();
  await page.locator('.spending li').first().waitFor();
  assert.ok(!/Kuře|polévka|rohlík/i.test(await text()));
});

await test('a limit: refused, saved, the default again', async () => {
  await go('/ucty');
  await page.locator('.accounts li', { hasText: 'petr' }).getByRole('link').click();
  const limit = page.getByLabel('Rozborů za den');
  assert.equal(await limit.getAttribute('placeholder'), '30');
  for (const wrong of ['201', '1,5']) {
    await limit.fill(wrong);
    await button('Uložit limit').click();
    await page.getByText('Zadej celé číslo 0 až 200').waitFor();
  }
  await limit.fill('5');
  await button('Uložit limit').click();
  await page.getByText('Limit je 5 rozborů na den.').waitFor();
  // Somebody else changes the account meanwhile.
  const petr = (await api('GET', '/users')).find(({ name }) => name === 'petr');
  await api('PUT', `/users/${petr.id}/daily-analyses`, { revision: petr.revision, limit: 7 });
  await limit.fill('9');
  await button('Uložit limit').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  await button('Uložit limit').click();
  await page.getByText('Limit je 9 rozborů na den.').waitFor();
  await limit.fill('');
  await button('Uložit limit').click();
  await page.getByText('Limit je 30 rozborů na den.').waitFor();
  await link('Zpět').click();
  assert.ok(!/limit \d/.test(await text('.accounts')));
});

await test('without analyses the place of the camera says so, and the rest works', async () => {
  await asPetr(async (other) => {
    await button('Můžu tohle?', {}, other).waitFor();
    const petr = (await api('GET', '/users')).find(({ name }) => name === 'petr');
    await api('PUT', `/users/${petr.id}/daily-analyses`, { revision: petr.revision, limit: 0 });
    await go('/', other);
    await other.reload();
    await settled(other);
    const off = button(/Vyfotit\s*vypnuto/, {}, other);
    await off.click();
    await other.getByText('zapnout je může správce').waitFor();
    await dialogButton('Zapsat jídlo', other).click();
    await other.getByRole('heading', { name: 'Zapsat jídlo' }).waitFor();
    assert.equal(await other.getByText('Galerie').count(), 0);
    await button('Čárový kód', {}, other).waitFor();
    await link('Zapsat ručně', other).click();
    await other.waitForURL(/novy/);
    // Products by their name need no analysis either. The sheet of the form does not come after who has left it.
    await go(`/znovu/${day()}/hledat`, other);
    await other.locator('#again-search').fill('jogurt');
    await button('Hledat výrobky', {}, other).click();
    await other.locator('.found-products .again').first().click();
    await other.waitForURL(/kod/);
    await button('Zapsat', { exact: true }, other).waitFor();
    // An unknown one is written from the package by hand, no photo of the table is offered.
    assert.equal(await other.getByText('Vyfotit').count(), 0);
    await go('/napoveda', other);
    await other.getByText('Proč nejde fotit').waitFor();
    assert.equal(await other.getByText('Můžu tohle?').count(), 0);
    await go('/recept/novy', other);
    await other.getByText('Rozbory přes AI má tvůj účet vypnuté').waitFor();
    await go('/spotreba', other);
    await other.getByText('vypnuto').waitFor();
    // Others are none of petr's business.
    for (const place of ['/ucty', '/ucty/1']) {
      await go(place, other);
      await other.getByText('Účty spravuje jen správce.').waitFor();
    }
  });
  await go('/ucty');
  await page.getByText('AI vypnutá').waitFor();
});

await test('the own limit is valid at once', async () => {
  await go('/ucty/1');
  await page.getByLabel('Rozborů za den').fill('0');
  await button('Uložit limit').click();
  await page.getByText('Rozbory jsou vypnuté.').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await button(/Vyfotit\s*vypnuto/).waitFor();
  await go('/ucty/1');
  await page.getByLabel('Rozborů za den').fill('');
  await button('Uložit limit').click();
  await page.getByText('Limit je 30 rozborů na den.').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await button('Můžu tohle?').waitFor();
  assert.equal((await api('GET', `/days/${day()}`)).entries.length, 4);
});

await test('who works for an account: presets, an own choice, a model that is gone', async () => {
  const petr = (await api('GET', '/users')).find(({ name }) => name === 'petr');
  await api('PUT', '/users/2/daily-analyses', { revision: petr.revision, limit: null });
  await go('/ucty/2');
  const which = page.locator('form', { hasText: 'Kdo počítá' });
  await which.getByText('Zkusit přesněji“ počítá Sonnet').waitFor();
  assert.equal(await which.locator('select').count(), 0);
  await which.getByText('Nejlevnější').click();
  await which.getByText('Všechno počítá Haiku').waitFor();
  await button('Uložit rozbory').click();
  await page.getByText('platí od dalšího rozboru').waitFor();
  await which.getByText('Vlastní').click();
  await page.getByLabel('Jídelní lístek: model').selectOption('claude-opus-5-6');
  await page.getByLabel('Zkusit přesněji: úsilí').selectOption('high');
  await button('Uložit rozbory').click();
  await go('/ucty');
  await page.getByText('rozbory: vlastní').waitFor();
  await go('/ucty/2');
  assert.equal(await page.getByLabel('Jídelní lístek: model').inputValue(), 'claude-opus-5-6');
  assert.equal(await page.getByLabel('Zkusit přesněji: úsilí').inputValue(), 'high');
  assert.equal(await page.getByLabel('Recept: model').inputValue(), 'claude-haiku-5-5');
  const { setting } = await api('GET', '/users/2/models');
  assert.deepEqual(setting.dishes, { model: 'claude-opus-5-6', effort: 'medium' });

  await page.route('**/api/users/2/models', async (route) => {
    const answer = await route.fetch();
    await route.fulfill({ response: answer, json: { ...await answer.json(), setting: { preset: 'cheap' }, lost: true } });
  });
  await go('/ucty');
  await go('/ucty/2');
  await page.getByText('už aplikace nenabízí').waitFor();
  await page.unroute('**/api/users/2/models');
});

await test('the person sees the name of the preset', async () => {
  await go('/spotreba');
  await reads(/Rozbory přes AI \| Levný/);
  const { revision } = (await api('GET', '/users')).find(({ name }) => name === 'eva');
  await api('PUT', '/users/1/models', { revision, setting: { preset: 'cheapest' } });
  await go('/nastaveni');
  await go('/spotreba');
  await reads(/Rozbory přes AI \| Nejlevnější/);
});

await end();
