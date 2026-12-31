// The built-in list of ordinary foods: what the search finds first, whose food
// wins, what the diary keeps and that all of it works without a signal.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, context, test, end, api, entries, go, goAnew, leaveBy, button, link, reads, text,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const search = page.locator('#add-search');
const hits = async () => (await page.locator('.offer').allInnerTexts()).map((one) => one.replace(/\u00a0/g, ' ').split('\n').filter(Boolean));
const names = async () => (await hits()).map(([name]) => name);
const byHand = async () => {
  await goAnew(`/new-entry/${day()}`);
  await search.waitFor();
};
const offer = (name) => page.locator('.offer').filter({ has: page.locator('strong', { hasText: new RegExp(`^${name.replace(/[()%]/g, '\\$&')}$`) }) });
const save = () => leaveBy(button('Uložit'));
const written = (many) => until(async () => {
  const all = await entries();
  assert.equal(all.length, many);
  return all;
});

/** What is typed and what has to be the first hit. */
const FIRST = {
  rohlík: 'Rohlík', rohlik: 'Rohlík', rohlíky: 'Rohlík', rohlíku: 'Rohlík', houska: 'Kaiserka', bageta: 'Bageta světlá', chleba: 'Chléb pšenično-žitný (kmínový)',
  chléb: 'Chléb pšenično-žitný (kmínový)', toust: 'Toustový chléb světlý', mléko: 'Mléko polotučné (1,5 %)', mleko: 'Mléko polotučné (1,5 %)', 'mléko plnotučné': 'Mléko plnotučné (3,3 %)',
  jogurt: 'Jogurt bílý (3,3 %)', 'řecký jogurt': 'Jogurt řecký 5 %', kefír: 'Kefír nízkotučný (1 %)', smetana: 'Smetana ke šlehání 31 %', 'zakysaná smetana': 'Zakysaná smetana 15 %',
  tvaroh: 'Tvaroh polotučný', 'tvaroh polotučný': 'Tvaroh polotučný', sýr: 'Eidam 45 % (tučný)', eidam: 'Eidam 45 % (tučný)', cottage: 'Cottage sýr', vejce: 'Vejce vařené',
  vajíčka: 'Vejce vařené', vajec: 'Vejce vařené', máslo: 'Máslo', másla: 'Máslo', olej: 'Olej slunečnicový', kuře: 'Kuře pečené s kůží', 'kuřecí prsa': 'Kuřecí prsa pečená bez kůže',
  'kuřecí stehno': 'Kuřecí stehno pečené s kůží', 'mleté hovězí': 'Mleté hovězí maso syrové (20 % tuku)', 'mleté maso': 'Mleté maso míchané syrové', uzené: 'Uzené maso (krkovice, plec)', steak: 'Hovězí roštěná na grilu', ryba: 'Losos pečený', kapr: 'Smažený kapr', popcorn: 'Popcorn na oleji', špekáček: 'Špekáček', buřt: 'Špekáček', 'uzená makrela': 'Makrela uzená', 'bramborový salát': 'Bramborový salát s majonézou', tatarka: 'Tatarská omáčka', hovězí: 'Hovězí maso dušené', vepřové: 'Vepřová pečeně', šunka: 'Šunka vepřová', šunky: 'Šunka vepřová',
  párky: 'Párek vepřový', salám: 'Měkký salám', losos: 'Losos pečený', tuňák: 'Tuňák v oleji okapaný', brambory: 'Brambory vařené', brambor: 'Brambory vařené', 'bramborová kaše': 'Bramborová kaše s mlékem a máslem',
  hranolky: 'Hranolky smažené', rýže: 'Rýže vařená', rýži: 'Rýže vařená', 'rýže vařená': 'Rýže vařená', těstoviny: 'Těstoviny vařené', špagety: 'Těstoviny vařené', knedlík: 'Houskový knedlík', knedlíky: 'Houskový knedlík',
  rajče: 'Rajče', rajčata: 'Rajče', okurka: 'Okurka salátová', okurek: 'Okurka salátová', paprika: 'Paprika červená', mrkev: 'Mrkev', cibule: 'Cibule', česnek: 'Česnek', zelí: 'Zelí bílé', brokolice: 'Brokolice vařená', špenát: 'Dušený špenát s česnekem',
  jablko: 'Jablko', jablka: 'Jablko', jablek: 'Jablko', banán: 'Banán', banány: 'Banán', hruška: 'Hruška', pomeranč: 'Pomeranč', jahody: 'Jahody', čočka: 'Čočka vařená', fazole: 'Fazole červené vařené', cizrna: 'Cizrna vařená',
  'ovesné vločky': 'Ovesné vločky', müsli: 'Müsli zapékané', ořechy: 'Vlašské ořechy', mandle: 'Mandle', cukr: 'Cukr krystal', med: 'Med', mouka: 'Hladká mouka', čokoláda: 'Mléčná čokoláda',
  káva: 'Káva černá', čaj: 'Čaj černý', pivo: 'Pivo světlé', víno: 'Víno červené', voda: 'Voda', džus: 'Pomerančový džus', řízek: 'Vepřový řízek smažený v trojobalu', řízky: 'Vepřový řízek smažený v trojobalu', guláš: 'Hovězí guláš', palačinky: 'Palačinky bez náplně',
  kakao: 'Kakao s mlékem', 'horká čokoláda': 'Horká čokoláda z plnotučného mléka', 'hořká čokoláda': 'Hořká čokoláda (70 % a víc)', maso: 'Vepřová pečeně', 'opečené mleté': 'Mleté maso míchané opečené',
  špek: 'Špek', koleno: 'Vepřové koleno pečené', 'přírodní řízek': 'Vepřová kýta pečená libová',
  // Not as they stand in the list.
  mrkve: 'Mrkev', mrkví: 'Mrkev', hovězího: 'Hovězí maso dušené', kuřecí: 'Kuřecí stehno pečené s kůží', mletého: 'Mleté maso míchané syrové', 'kuřecího masa': 'Kuřecí stehno pečené s kůží', 'rybího filé': 'Aljašská treska pečená', soli: 'Sůl', mléka: 'Mléko polotučné (1,5 %)', mlékem: 'Mléko polotučné (1,5 %)',
  ořechů: 'Vlašské ořechy', kávy: 'Káva černá', vody: 'Voda', polévky: 'Bramboračka', sýrem: 'Eidam 45 % (tučný)', okurky: 'Okurka salátová',
};

await test(`${Object.keys(FIRST).length} ordinary words find the ordinary thing first`, async () => {
  await byHand();
  assert.ok(Object.keys(FIRST).length >= 60);
  assert.deepEqual(await names(), [], 'nothing is offered before something is typed');
  const wrong = [];
  for (const [typed, wanted] of Object.entries(FIRST)) {
    await search.fill(typed);
    const [first] = await names();
    if (first !== wanted) wrong.push(`${typed}: ${first} instead of ${wanted}`);
  }
  assert.deepEqual(wrong, []);
  await search.fill('müsli');
  assert.deepEqual((await names()).slice(0, 2), ['Müsli zapékané', 'Müsli sypané']);
  await search.fill('xyzq');
  assert.deepEqual(await names(), []);
});

await test('a basic food is written with its values and says where they are from', async () => {
  await byHand();
  await search.fill('rohlík');
  assert.match((await hits())[0][1], /^základní potravina, 2 g tuku a 272 kcal ve 100 g$/);
  await offer('Rohlík').click();
  await page.locator('[id^=item-grams-]').first().fill('86');
  await button('Přidat položku').click();
  await search.fill('svíčková na smetaně');
  assert.match((await hits())[0][1], /^základní potravina, odhad, /);
  await page.locator('.offer').first().click();
  await save();
  const [entry] = await written(1);
  const [roll, sauce] = entry.items;
  assert.deepEqual([roll.name, roll.grams, roll.kcal, roll.source ?? null], ['Rohlík', 86, 234, null]);
  assert.ok(sauce.fat_high > sauce.fat, 'an estimate has an upper one too');
  await go(`/entries/${day()}/${entry.id}`);
  await reads(/Rohlík \| 86 g, 234 kcal, základní potravina, USDA/);
  await reads(/základní potravina, odhad z receptu podle USDA/);

  // Values written over are the person's, not those of USDA.
  await api('PUT', `/entries/${entry.id}`, { revision: entry.revision, date: entry.date, time: entry.time, meal: entry.meal, title: entry.title, flags: entry.flags, items: [{ ...item('Rohlík', 86, 300, 9, 43, 9), fiber: 2 }] });
  await goAnew(`/entries/${day()}/${entry.id}`);
  await reads(/300 kcal/);
  assert.doesNotMatch(await text(), /USDA/);
});

const flagButton = (name) => page.locator(`[data-focus="flag-${name}"]`);
const isPressed = (name) => flagButton(name).getAttribute('aria-pressed');
const addBasic = async (typed, name) => {
  if (!await search.isVisible()) await button('Přidat položku').click();
  await search.fill(typed);
  await offer(name).click();
};

await test('plain foods are known not to be fried: nothing is asked and nothing is unknown', async () => {
  await byHand();
  await addBasic('rýže', 'Rýže vařená');
  await addBasic('jablko', 'Jablko');
  await until(async () => assert.equal(await isPressed('none'), 'true'));
  await save();
  const [entry] = await written(1);
  assert.deepEqual([entry.flags, entry.verdict.causes], [[], []]);
  await go(`/entries/${day()}/${entry.id}`);
  await reads(/V pohodě/);
  assert.doesNotMatch(await text(), /jestli to.není smažené/);

  // Nobody knows what is typed by hand, so the whole is not known any more.
  await link('Upravit').first().click();
  await button('Přidat položku').click();
  await search.fill('něco od babičky');
  await button('Nová položka').click();
  // Its row comes only after the sheet is gone; the last one before that is the apple.
  const blank = page.locator('.item-edit', { hasText: 'Doplň hodnoty' });
  await blank.getByLabel('Energie (kcal)').fill('50');
  await blank.getByLabel('Tuky (g)').fill('1');
  await until(async () => assert.equal(await isPressed('none'), 'false'));
  await save();
  await until(async () => assert.equal((await entries())[0].flags, null));
});

await test('fried ones are known to be fried, and what depends on the pan is asked about', async () => {
  await byHand();
  await addBasic('hranolky', 'Hranolky smažené');
  await addBasic('jablko', 'Jablko');
  await until(async () => assert.equal(await isPressed('fried'), 'true'));
  await save();
  assert.deepEqual((await written(1))[0].flags, ['fried']);
  await byHand();
  await addBasic('vejce sázené', 'Vejce sázené');
  await addBasic('rohlík', 'Rohlík');
  assert.equal(await isPressed('none'), 'false');
  await save();
  const eggs = (await written(2)).find(({ title }) => title === 'Vejce sázené');
  assert.equal(eggs.flags, null);
  assert.ok(eggs.verdict.causes.includes('unknown_flags'));
});

await test('what the person says about them counts more, and a basic food rewritten by hand is not known', async () => {
  await byHand();
  await addBasic('brambory vařené', 'Brambory vařené');
  await flagButton('fried').click();
  await addBasic('jablko', 'Jablko');
  await save();
  assert.deepEqual((await written(1))[0].flags, ['fried']);
  await byHand();
  await addBasic('brambory vařené', 'Brambory vařené');
  await button('Hodnoty').click();
  await page.getByLabel('Tuky (g)').fill('9');
  await until(async () => assert.equal(await isPressed('none'), 'false'));
  await save();
  const all = await written(2);
  assert.ok(all.some(({ flags }) => flags === null));
});

await test('own foods come first and win over a basic one of the same name', async () => {
  await api('POST', '/foods', { name: 'Rohlík', per_100: { kcal: 300, protein: 9, carbs: 55, fat: 4, fiber: 3 }, codes: [], flags: null });
  await api('POST', '/foods', { name: 'Domácí tvaroh', per_100: { kcal: 120, protein: 14, carbs: 4, fat: 5, fiber: 0 }, codes: [], flags: null });
  await byHand();
  await search.fill('rohlík');
  const found = await hits();
  assert.match(found[0].join(' '), /^Rohlík vlastní potravina/);
  assert.equal(found.filter(([name]) => name === 'Rohlík').length, 1);
  await search.fill('pečivo');
  assert.match((await hits())[0].join(' '), /^Rohlík vlastní potravina/, 'also when another name of the basic one was typed');
  await search.fill('tvaroh');
  assert.deepEqual((await names()).slice(0, 2), ['Domácí tvaroh', 'Tvaroh polotučný']);
});

await test('what was eaten is offered once, as much as the last time', async () => {
  for (const _ of [1, 2]) {
    await byHand();
    await search.fill('banán');
    assert.equal((await names()).filter((name) => name === 'Banán').length, 1);
    await offer('Banán').click();
    await save();
    await page.waitForURL(/#\/(day\/.*)?$/);
  }
  await written(2);
});

await test('"Znovu" finds it too and begins a meal with it, once', async () => {
  await go('/again');
  await page.locator('#again-search').fill('avokádo');
  await link(/Avokádo/).click();
  await page.locator('.items-edit > li').waitFor();
  await until(async () => assert.match(page.url(), new RegExp(`#/new-entry/${day()}$`)));
  await page.waitForTimeout(500);
  await page.reload();
  await reads(/Pokračuješ v rozepsaném jídle/);
  assert.equal(await page.locator('.items-edit > li').count(), 1);
  await save();
  const [entry] = await written(1);
  assert.deepEqual([entry.title, entry.items[0].grams, entry.items[0].kcal], ['Avokádo', 100, 160]);
});

const eat = (title, items) => api('POST', '/entries', { key: newKey(), date: day(), time: '08:00', meal: 'breakfast', title, flags: [], items });
const single = (name) => page.locator('section', { hasText: 'Jednotlivé potraviny' }).last().getByRole('link', { name });

await test('"Znovu" still finds a basic food that was a part of a meal', async () => {
  await eat('Snídaně', [item('Rohlík', 86, 234, 9.3, 42.7, 2.1, 2.1, 1.9), item('Máslo', 10, 72, 0.1, 0, 8.1, 8.1, 0)]);
  await goAnew('/again');
  await page.locator('#again-search').fill('rohlík');
  await single(/^Rohlík 86 g/).waitFor();
});

await test('"Znovu" puts in the one that was tapped, not another of the same name', async () => {
  await eat('Svačina', [item('Rohlík', 43, 180, 4, 21, 9, 9, 1), item('Čaj', 200, 2, 0, 0, 0, 0, 0)]);
  for (const [words, fat] of [[/^Rohlík základní potravina/, 1], [/^Rohlík 43 g/, 9]]) {
    const before = (await entries()).length;
    await goAnew('/again');
    await page.locator('#again-search').fill('rohlík');
    await single(words).click();
    await page.locator('.items-edit > li').waitFor();
    await save();
    const all = await written(before + 1);
    assert.equal(all.find(({ title }) => title === 'Rohlík').items[0].fat, fat);
    await api('DELETE', `/entries/${all.find(({ title }) => title === 'Rohlík').id}`);
  }
});

await test('water written by hand is not from USDA', async () => {
  await eat('Pití', [item('Voda', 250, 0, 0, 0, 0, 0, 0)]);
  const [entry] = await written(1);
  await go(`/entries/${day()}/${entry.id}`);
  await reads(/Voda \| 250 g/);
  assert.doesNotMatch(await text(), /USDA/);
});

await test('a recipe takes them as well', async () => {
  const meal = await api('POST', '/meals', { key: newKey(), title: 'Zkušební kaše', flags: [], portions: 2, cooked_grams: null, unknown: [], items: [item('Voda na kaši', 200, 0, 0, 0, 0, 0, 0)] });
  await go(`/meals/${meal.id}`);
  await button('Přidat položku').click();
  await search.fill('vločky');
  await offer('Ovesné vločky').click();
  await save();
  await until(async () => {
    const [{ items }] = await api('GET', '/meals');
    assert.deepEqual(items.map(({ name, kcal }) => [name, kcal]), [['Voda na kaši', 0], ['Ovesné vločky', 190]]);
  });
});

await test('fat added to such a meal stays when another basic food comes in, and is no food to look up', async () => {
  await byHand();
  await search.fill('rohlík');
  await offer('Rohlík').click();
  await save();
  const [{ id }] = await written(1);
  // Saving leads home; going on before that would be overtaken by it.
  await page.locator('.left-amount').waitFor();
  await go(`/entries/${day()}/${id}`);
  await button(/^Tuk navíc/).click();
  await button('Lžička 5 g').click();
  const fatOf = async () => (await entries())[0].added_fat?.grams;
  await until(async () => assert.equal(await fatOf(), 5));
  await reads(/základní potravina, USDA/);
  await link('Upravit').first().click();
  await button('Přidat položku').click();
  await search.fill('jablko');
  await offer('Jablko').click();
  await save();
  await until(async () => assert.equal((await entries())[0].items.length, 3));
  assert.equal(await fatOf(), 5);
  await goAnew(`/again/${day()}`);
  await page.locator('#again-search').fill('tuk navíc');
  await reads(/Nic takového tu není/);
});

await test('without a signal it is found and written later', async () => {
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.reload();
  await until(() => page.evaluate(() => { if (!navigator.serviceWorker.controller) throw new Error('not yet'); }));
  await context.setOffline(true);
  await goAnew(`/new-entry/${day()}`);
  await search.fill('jablko');
  assert.equal((await names())[0], 'Jablko');
  await offer('Jablko').click();
  await reads(/Celkem 78 kcal/);
  await context.setOffline(false);
  await save();
  const [entry] = await written(1);
  assert.equal(entry.title, 'Jablko');
});

await end();
