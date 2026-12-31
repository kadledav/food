// What the analyses cost, how many of them an account may have, and what the
// screens look like without any.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { PASSWORD, item, start } from '../lib/world.mjs';

const { page, network, newPhone, logInFirstTime, test, end, api, addEntry, addPhotoEntry, analysed, settled, go, button, link, dialogButton, noDialog, text, reads, photo, choosePhoto, openWords } = await start({ dailyAnalyses: 30 });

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
  await go('/settings');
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
  await go('/spending');
  assert.equal(await page.locator('.spending li').count(), 6);
  await button('Zobrazit starší').click();
  assert.ok(await page.locator('.spending li').count() >= 9);
  assert.equal(await page.evaluate(() => [...document.querySelectorAll('.spending li')].indexOf(document.activeElement)), 6);
});

await test('accounts: this week in numbers, more behind them, never what was eaten', async () => {
  await go('/accounts');
  const eva = page.locator('.accounts li', { hasText: 'eva' });
  await eva.getByText('Naposledy dnes').waitFor();
  const list = await text('.accounts');
  assert.match(list, /Naposledy dnes ?\|? ?méně než 0,01 \$ \| Tento týden: 1 den, 4 jídla, 3 rozbory \(1 se nepovedl\)/);
  assert.match(list, /petr \| .*nepoužitý/);
  assert.match(await text(), /Databáze má .*MB, z toho fotky/);
  assert.ok(!/Kuře|polévka|rohlík/i.test(await text()));
  // The name and the numbers are one link: whoever taps either of them gets there.
  assert.equal(await eva.getByRole('link').count(), 1);
  await eva.getByText('Tento týden').click();
  await page.getByRole('heading', { name: 'eva' }).waitFor();
  await link('Zpět').click();
  await eva.getByText('eva', { exact: true }).click();
  await page.getByRole('heading', { name: 'eva' }).waitFor();
  await page.locator('.spending li').first().waitFor();
  assert.ok(!/Kuře|polévka|rohlík/i.test(await text()));
});

await test('a limit: refused, saved, the default again', async () => {
  await go('/accounts');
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

await test('what is not saved for an account is not lost without a question', async () => {
  const leave = async (answer) => {
    await link('Zpět').click();
    await page.getByText('Odejít bez uložení?').waitFor();
    await dialogButton(answer).click();
  };
  await go('/accounts/2');
  const limit = page.getByLabel('Rozborů za den');
  await limit.fill('6');
  await leave('Zůstat');
  assert.equal(await limit.inputValue(), '6');
  await button('Uložit limit').click();
  await page.getByText('Limit je 6 rozborů na den.').waitFor();
  // The other form is not saved by that.
  await page.locator('form', { hasText: 'Kdo počítá' }).getByText('Nejlevnější').click();
  await leave('Zůstat');
  await page.locator('form', { hasText: 'Kdo počítá' }).getByText('Levný', { exact: true }).click();
  await limit.fill('');
  await button('Uložit limit').click();
  await page.getByText('Limit je 30 rozborů na den.').waitFor();
  await limit.fill('nic');
  // Whoever goes back again while it asks is not asked twice, and what is written stays.
  const question = page.getByRole('dialog', { name: 'Odejít bez uložení?' });
  const back = (times = 1) => page.evaluate((count) => { for (let n = 0; n < count; n++) history.back(); }, times);
  await link('Zpět').click();
  await question.waitFor();
  for (const times of [1, 2]) {
    await back(times);
    // The screen answers only after the browser has gone there.
    await page.evaluate(() => new Promise((resolve) => { setTimeout(resolve, 300); }));
    assert.equal(await question.count(), 1);
  }
  // The answer counts only when the question is gone, a few ms after the tap; going back before that still belongs to it.
  const stay = async () => {
    await dialogButton('Zůstat').click();
    await noDialog();
  };
  await stay();
  assert.equal(await limit.inputValue(), 'nic');
  await back(2);
  await page.evaluate(() => new Promise((resolve) => { setTimeout(resolve, 300); }));
  if (await question.count() > 0) await stay();
  assert.equal(await limit.inputValue(), 'nic');
  await back();
  await question.waitFor();
  await dialogButton('Odejít').click();
  await page.getByRole('heading', { name: 'Účty' }).waitFor();
});

await test('no word of a button is broken on a small screen with large text', async () => {
  const before = page.viewportSize();
  await page.setViewportSize({ width: 320, height: 568 });
  await page.evaluate(() => { document.documentElement.style.fontSize = '200%'; });
  await go('/accounts');
  await button('Zablokovat').waitFor();
  const broken = await page.locator('.accounts button').evaluateAll((all) => all.flatMap((one) => {
    const [node] = one.childNodes;
    return [...node.data.matchAll(/\S+/g)].filter(({ 0: word, index }) => {
      const range = document.createRange();
      range.setStart(node, index);
      range.setEnd(node, index + word.length);
      return new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size > 1;
    }).map(([word]) => word);
  }));
  assert.deepEqual(broken, []);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize(before);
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
    await other.waitForURL(/new-entry/);
    // Products by their name need no analysis either. The sheet of the form does not come after who has left it.
    await go(`/again/${day()}/search`, other);
    await other.locator('#again-search').fill('jogurt');
    await button('Hledat výrobky', {}, other).click();
    await other.locator('.found-products .again').first().click();
    await other.waitForURL(/scan/);
    await button('Zapsat', { exact: true }, other).waitFor();
    // An unknown one is written from the package by hand, no photo of the table is offered.
    assert.equal(await other.getByText('Vyfotit').count(), 0);
    await go('/help', other);
    await other.getByText('Proč nejde fotit').waitFor();
    assert.equal(await other.getByText('Můžu tohle?').count(), 0);
    await go('/recipes/new', other);
    await other.getByText('Rozbory přes AI má tvůj účet vypnuté').waitFor();
    await go('/spending', other);
    await other.getByText('vypnuto').waitFor();
    // Others are none of petr's business.
    for (const place of ['/accounts', '/accounts/1']) {
      await go(place, other);
      await other.getByText('Účty spravuje jen správce.').waitFor();
    }
  });
  await go('/accounts');
  await page.getByText('AI vypnutá').waitFor();
});

await test('the buttons for photos go as soon as the server refuses one', async () => {
  const set = async (limit) => {
    const { revision } = (await api('GET', '/users')).find(({ name }) => name === 'eva');
    await api('PUT', '/users/1/daily-analyses', { revision, limit });
  };
  await go('/');
  await button('Můžu tohle?').waitFor();
  await set(0);
  // More photos at once: nobody has to wait for tomorrow.
  await button('Jinak').click();
  await choosePhoto(await Promise.all([10, 130].map((hue) => photo({ hue }))), page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }));
  await reads(/tvůj účet vypnuté, zapnout je může správce\. (Jídlo se zapíše|Jídla se zapíšou) bez hodnot/, '.photos');
  assert.ok(!/Zítra/.test(await text('.photos')));
  await link('Zahodit').click();
  await dialogButton('Zahodit').click();
  await button('Můžu tohle?').waitFor();
  await openWords('Nové jídlo', 'polévka');
  await button('Zapsat', { exact: true }).click();
  await button(/Vyfotit\s*vypnuto/).waitFor();
  // Why older ones failed is no advice any more.
  await page.route('**/api/days/**', async (route) => {
    const answer = await route.fetch();
    const body = (await answer.text()).replaceAll('"code":"not_allowed"', '"code":"daily_limit"').replaceAll(/"message":"Rozbory má[^"]*"/g, '"message":"Rozbor zkus zítra."');
    await route.fulfill({ response: answer, body });
  });
  await go('/accounts');
  await go('/');
  await reads(/čeká na tebe\. Rozbory má tvůj účet vypnuté, zapnout je může správce\. Hodnoty doplň ručně/);
  assert.doesNotMatch(await text(), /zítra/);
  await page.unroute('**/api/days/**');
  assert.equal(await button('Můžu tohle?').count(), 0);
  await set(null);
  await page.reload();
  await settled();
  await button('Můžu tohle?').waitFor();
});

await test('small numbers and sums with an unknown part read well', async () => {
  const change = async (route) => {
    const answer = await route.fetch();
    const use = await answer.json();
    Object.assign(use, { limit: 1, spent: 1 });
    Object.assign(use.weeks[0], { requests: 2, unusable: 0, failed: 0, cost: 700, unpriced: 1 });
    Object.assign(use.months[0], { requests: 3, unusable: 0, failed: 0, cost: 21_000, unpriced: 1 });
    await route.fulfill({ response: answer, json: use });
  };
  await page.route('**/api/usage', change);
  await go('/accounts');
  await go('/spending');
  await reads(/Rozbory přes AI \| Levný \| Všechno počítá levný model, jen „Zkusit přesněji“ silnější\. \| Dnes \| 1 z 1 rozboru \| Tento týden \| cena neznámá \| 2 rozbory \| Tento měsíc \| aspoň 0,02 \$ \| 3 rozbory/);
  await page.unroute('**/api/usage', change);
  await go('/accounts/2');
  const limit = page.getByLabel('Rozborů za den');
  for (const [number, words] of [['1', '1 rozbor'], ['2', '2 rozbory'], ['5', '5 rozborů'], ['', '30 rozborů']]) {
    await limit.fill(number);
    await button('Uložit limit').click();
    await page.getByText(`Limit je ${words} na den.`).waitFor();
  }
});

await test('an amount of money stays whole on a small screen with large text', async () => {
  const before = page.viewportSize();
  // A tiny sum, one with an unknown part, and a large one.
  const change = async (route) => {
    const answer = await route.fetch();
    const activity = await answer.json();
    const [first, second] = activity.accounts;
    Object.assign(first.week, { cost: 700, unpriced: 0 });
    Object.assign(second.week, { requests: 9, cost: 123_456_000, unpriced: 1 });
    await route.fulfill({ response: answer, json: activity });
  };
  await page.route('**/api/activity', change);
  await page.setViewportSize({ width: 320, height: 568 });
  await go('/spending');
  await go('/accounts');
  await page.evaluate(() => { document.documentElement.style.fontSize = '210%'; });
  const found = await page.locator('.use .cost').evaluateAll((all) => all.map((cost) => {
    const node = cost.firstChild;
    const range = document.createRange();
    range.setStart(node, node.data.search(/\d/));
    range.setEnd(node, node.data.length);
    return [node.data.replaceAll('\u00a0', ' '), new Set([...range.getClientRects()].map(({ top }) => Math.round(top))).size];
  }));
  assert.deepEqual(found, [['méně než 0,01 $', 1], ['aspoň 123,46 $', 1]]);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await page.unroute('**/api/activity', change);
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize(before);
});

await test('the own limit is valid at once', async () => {
  await go('/accounts/1');
  await page.getByLabel('Rozborů za den').fill('0');
  await button('Uložit limit').click();
  await page.getByText('Rozbory jsou vypnuté.').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await button(/Vyfotit\s*vypnuto/).waitFor();
  await go('/accounts/1');
  await page.getByLabel('Rozborů za den').fill('');
  await button('Uložit limit').click();
  await page.getByText('Limit je 30 rozborů na den.').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await button('Můžu tohle?').waitFor();
  assert.equal((await api('GET', `/days/${day()}`)).entries.length, 5);
});

/** Until it is saved, leaving asks; the notice may still be that of an earlier save. */
const saveModels = async () => {
  const saved = page.waitForResponse((answer) => answer.request().method() === 'PUT');
  await button('Uložit rozbory').click();
  assert.equal((await saved).status(), 200);
  await settled();
};

await test('who works for an account: presets, an own choice, a model that is gone', async () => {
  const petr = (await api('GET', '/users')).find(({ name }) => name === 'petr');
  await api('PUT', '/users/2/daily-analyses', { revision: petr.revision, limit: null });
  await go('/accounts/2');
  const which = page.locator('form', { hasText: 'Kdo počítá' });
  await which.getByText('Zkusit přesněji“ počítá Sonnet').waitFor();
  assert.equal(await which.locator('select').count(), 0);
  await which.getByText('Nejlevnější').click();
  await which.getByText('Všechno počítá Haiku').waitFor();
  await button('Uložit rozbory').click();
  await page.getByText('platí od dalšího rozboru').waitFor();
  await which.getByText('Vlastní').click();
  await page.getByLabel('Můžu tohle? a jídelní lístek: model').selectOption('claude-opus-5-6');
  await page.getByLabel('Zkusit přesněji: úsilí').selectOption('high');
  await saveModels();
  await go('/accounts');
  await page.getByText('rozbory: vlastní').waitFor();
  await go('/accounts/2');
  assert.equal(await page.getByLabel('Můžu tohle? a jídelní lístek: model').inputValue(), 'claude-opus-5-6');
  assert.equal(await page.getByLabel('Zkusit přesněji: úsilí').inputValue(), 'high');
  assert.equal(await page.getByLabel('Recept: model').inputValue(), 'claude-haiku-5-5');
  const { setting } = await api('GET', '/users/2/models');
  assert.deepEqual(setting.dishes, { model: 'claude-opus-5-6', effort: 'medium' });

  await page.route('**/api/users/2/models', async (route) => {
    const answer = await route.fetch();
    await route.fulfill({ response: answer, json: { ...await answer.json(), setting: { preset: 'cheap' }, lost: true } });
  });
  await go('/accounts');
  await go('/accounts/2');
  await page.getByText('už aplikace nenabízí').waitFor();
  await page.unroute('**/api/users/2/models');
});

/** An administrator who is quicker: changes the account of petr behind the page. */
const meanwhile = async (path, change) => {
  const { revision } = (await api('GET', '/users')).find(({ name }) => name === 'petr');
  await api('PUT', `/users/2/${path}`, { revision, ...change });
};

/** From an account with something written that is not to be saved. */
const leaveUnsaved = async () => {
  await link('Zpět').click();
  await page.getByText('Odejít bez uložení?').waitFor();
  await dialogButton('Odejít').click();
  await page.getByRole('heading', { name: 'Účty' }).waitFor();
};

await test('the chosen model is said also in words, with how much dearer it is', async () => {
  await go('/accounts/2');
  const models = page.locator('form', { hasText: 'Kdo počítá' });
  await models.getByText('Vlastní').click();
  const recipe = page.getByLabel('Recept: model');
  assert.equal(await recipe.locator('option').count(), 3);
  await recipe.selectOption('claude-sonnet-5-6');
  await page.getByLabel('Recept: úsilí').selectOption('low');
  await reads(/^Recept.*Sonnet 5\.6, malé úsilí: asi 1,1 centu za fotku, 18krát víc než „Levný“\.$/, '.worker:has-text("Recept")');
  await recipe.selectOption('claude-haiku-5-5');
  await reads(/Haiku 5\.5, malé úsilí: asi 0,06 centu za fotku\.$/, '.worker:has-text("Recept")');
  // More thinking costs more, with each of the models.
  await page.getByLabel('Recept: úsilí').selectOption('high');
  await reads(/Haiku 5\.5, velké úsilí: asi 0,08 centu za fotku\.$/, '.worker:has-text("Recept")');
  assert.match((await recipe.locator('option').allInnerTexts())[1], /^Sonnet.5\.6, asi 1,6.centu$/);
  await leaveUnsaved();
});

await test('after a refusal of one form the other shows what a colleague chose', async () => {
  await go('/accounts');
  await go('/accounts/2');
  const models = page.locator('form', { hasText: 'Kdo počítá' });
  const checked = () => models.locator('input[type=radio]:checked').inputValue();
  assert.equal(await checked(), 'own');
  await meanwhile('models', { setting: { preset: 'cheapest' } });
  const limit = page.getByLabel('Rozborů za den');
  await limit.fill('12');
  await button('Uložit limit').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  assert.deepEqual([await checked(), await limit.inputValue()], ['cheapest', '12']);
  await button('Uložit limit').click();
  await page.getByText('Limit je 12 rozborů na den.').waitFor();
  await button('Uložit rozbory').click();
  await page.getByText('platí od dalšího rozboru').waitFor();
  assert.deepEqual((await api('GET', '/users/2/models')).setting, { preset: 'cheapest' });

  // And the other way round.
  await meanwhile('daily-analyses', { limit: 13 });
  await models.getByText('Levný', { exact: true }).click();
  await button('Uložit rozbory').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  assert.deepEqual([await checked(), await limit.inputValue()], ['cheap', '13']);
  await leaveUnsaved();
});

await test('a lost setting does not count as saved', async () => {
  const lose = async (route) => {
    if (route.request().method() !== 'GET') {
      await route.continue();
      return;
    }
    const answer = await route.fetch();
    await route.fulfill({ response: answer, json: { ...await answer.json(), setting: { preset: 'cheap' }, lost: true } });
  };
  await page.route('**/api/users/2/models', lose);
  await go('/accounts');
  await go('/accounts/2');
  await page.getByText('už aplikace nenabízí').waitFor();
  await meanwhile('daily-analyses', { limit: 14 });
  await button('Uložit rozbory').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  assert.equal((await api('GET', '/users/2/models')).setting.preset, 'cheapest');
  await saveModels();
  await page.unroute('**/api/users/2/models', lose);
  assert.equal((await api('GET', '/users/2/models')).setting.preset, 'cheap');
});

await test('what a colleague saves while the page loads is not overwritten unseen', async () => {
  /** Opens the account, and the answer of `late` comes only after the one of `early` and the change. */
  const openLate = async (late, early, change) => {
    await go('/accounts');
    const read = page.waitForResponse((answer) => new URL(answer.url()).pathname === early && answer.request().method() === 'GET');
    const hold = async (route) => {
      await read;
      await change();
      await route.continue();
    };
    await page.route(`**${late}`, hold, { times: 1 });
    await go('/accounts/2');
    await page.getByLabel('Rozborů za den').waitFor();
  };
  await go('/');
  await meanwhile('models', { setting: { preset: 'cheap' } });
  await openLate('/api/users', '/api/users/2/models', () => meanwhile('models', { setting: { preset: 'cheapest' } }));
  await button('Uložit rozbory').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  assert.equal((await api('GET', '/users/2/models')).setting.preset, 'cheapest');
  await leaveUnsaved();

  await openLate('/api/users/2/models', '/api/users', () => meanwhile('daily-analyses', { limit: 17 }));
  assert.equal(await page.getByLabel('Rozborů za den').inputValue(), '14');
  await button('Uložit limit').click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  assert.equal((await api('GET', '/users')).find(({ name }) => name === 'petr').daily_analyses, 17);
  await leaveUnsaved();
});

await test('how much dearer a stronger model is comes from the prices', async () => {
  const words = async (usual) => {
    const change = async (route) => {
      const answer = await route.fetch();
      const known = await answer.json();
      await route.fulfill({ response: answer, json: { ...known, usual: { ...known.usual, ...usual } } });
    };
    await page.route('**/api/users/2/models', change);
    await go('/accounts');
    await go('/accounts/2');
    const models = page.locator('form', { hasText: 'Kdo počítá' });
    await models.getByText('Vlastní').click();
    const said = await models.locator('.about-models .hint').first().textContent();
    await page.unroute('**/api/users/2/models', change);
    await leaveUnsaved();
    return said.replaceAll('\u00a0', ' ');
  };
  assert.match(await words({}), /^Silnější model stojí nejméně 18krát víc a lepší odhad nezaručuje\./);
  assert.match(await words({ cost: 1_000 }), /^Silnější model stojí nejméně 11krát víc a /);
  assert.match(await words({ model: 'claude-opus-5-6', cost: 24_000 }), /^Silnější model lepší odhad nezaručuje\./);
  assert.match(await words({ model: 'my-model', cost: null }), /^Silnější model lepší odhad nezaručuje\./);
});

await test('nothing more thorough is promised where the same model tries again', async () => {
  const entry = await analysed((await addPhotoEntry({ note: 'guláš' })).id);
  const open = async () => {
    await go('/');
    await page.reload();
    await settled();
    await go(`/entries/${day()}/${entry.id}`);
    await button('Opravit').click();
    await button('Nový rozbor').click();
  };
  await open();
  await page.getByText('Důkladnější rozbor začne znovu').waitFor();
  const { revision } = (await api('GET', '/users')).find(({ name }) => name === 'eva');
  await api('PUT', '/users/1/models', { revision, setting: { preset: 'cheapest' } });
  await open();
  await page.getByText('přesnější být nemusí').waitFor();
  assert.equal(await page.getByText('Důkladnější').count(), 0);
  const now = (await api('GET', '/users')).find(({ name }) => name === 'eva');
  await api('PUT', '/users/1/models', { revision: now.revision, setting: { preset: 'cheap' } });
  await go('/');
  await page.reload();
  await settled();
});

await test('the person sees the name of the preset', async () => {
  await go('/spending');
  await reads(/Rozbory přes AI \| Levný/);
  const { revision } = (await api('GET', '/users')).find(({ name }) => name === 'eva');
  await api('PUT', '/users/1/models', { revision, setting: { preset: 'cheapest' } });
  await go('/settings');
  await go('/spending');
  await reads(/Rozbory přes AI \| Nejlevnější/);
});

await end();
