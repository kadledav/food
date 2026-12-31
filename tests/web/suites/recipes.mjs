// A recipe: read from a text or a photo, looked at, saved and eaten by
// portions or by weight.

import assert from 'node:assert/strict';

import { day, until, untilTrue } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addEntry, entries, photo, go, leaveBy, fresh, button, link, dialogButton, reads, text, settled, online, choosePhoto,
} = await start({ beforeEach: 'startOver' });

const meals = () => api('GET', '/meals');
const drafts = () => api('GET', '/drafts');
const count = (many) => until(async () => {
  const all = await entries();
  assert.equal(all.length, many);
  return all;
});
const isSaved = () => page.waitForURL(/portion\/new/);
const readText = async (words) => {
  await go('/recipes/new');
  await page.locator('#recipe-text').fill(words);
  await button('Přečíst').click();
  await reads(/Sedí recept/);
};

await test('a text: read, looked at once, saved and eaten; next time by one tap', async () => {
  await go('/again');
  await link('Nový recept').click();
  await page.locator('#recipe-text').fill('Kuřecí rizoto pro 4: 400 g kuřecích prsou, 250 g rýže, 2 lžíce oleje, 100 g cibule');
  await button('Přečíst').click();
  await reads(/Sedí recept/);
  await button('Uložit').click();
  await isSaved();
  const [meal] = await meals();
  assert.deepEqual([meal.portions, meal.unknown, meal.items.length], [4, [], 4]);
  await reads(/pak dnes zbude/);
  await button('porce a půl').click();
  await button('Zapsat', { exact: true }).click();
  const [entry] = await count(1);
  assert.deepEqual([entry.title, entry.portion], [meal.title, 1.5]);

  // Another amount where it was tapped.
  await button('Jiné množství').click();
  await dialogButton('půlka porce').click();
  await untilTrue(async () => (await entries())[0].portion === 0.5);
  assert.deepEqual(await drafts(), []);

  await go('/again');
  await button(/rizoto/).click();
  assert.deepEqual((await count(2)).map(({ portion }) => portion), [0.5, 0.5]);
});

await test('with an ingredient that nobody knows nothing looks complete', async () => {
  await readText('300 g kuřecích prsou, 200 g rýže, 20 g chilli pasty');
  await button('Uložit').click();
  await reads(/na kolik porcí to je/);
  assert.deepEqual(await meals(), []);
  await button('4', { exact: true }).click();
  await button('Uložit').click();
  await isSaved();
  await reads(/Nezapočítané: chilli pasty/);
  await reads(/nejméně [^|]*g tuku/);
  await link('Teď ne').click();
  // One tap would write something that has to be looked at first.
  await go('/again');
  await page.locator('.again-list a.again').click();
  await page.waitForURL(/portion$/);
  await button('Zapsat', { exact: true }).click();
  const [entry] = await count(1);
  assert.deepEqual(entry.unknown, ['chilli pasty']);
  await reads(/chybí část jednoho jídla/);
  await page.locator(`[data-focus=entry-${entry.id}]`).click();
  await reads(/Nezapočítané: chilli pasty/);
  await reads(/neví se, kolik má tuku a energie/);
});

await test('over the limit by a trifle, with something in no sum: at least so much', async () => {
  await api('POST', '/entries', { key: newKey(), title: 'Řízek', flags: [], items: [item('řízek', 300, 900, 30, 60, 50.4)], unknown: ['omáčka'] });
  await go('/');
  await reads(/Dnes přes limit nejméně o[ |]+0,4 g tuku/);
});

await test('losing weight: the energy of something incomplete is only a bound', async () => {
  const { profile, revision } = await api('GET', '/profile');
  const weight = { date: day(), kg: 80 };
  await api('PUT', `/weights/${weight.date}`, { kg: weight.kg });
  await api('PUT', '/profile', { revision, profile: { ...profile, goal: 'lose', pace: 0.25, height_cm: 170, birth_year: 1985, sex: 'female', activity: 'light', target_weight_kg: 70 } });
  const { id } = await api('POST', '/meals', { key: newKey(), title: 'Rizoto', items: [item('rýže', 200, 700, 14, 150, 2)], flags: [], unknown: ['pasta'], portions: 2 });
  await go(`/meals/${id}/portion`);
  await page.reload();
  await reads(/nejméně 350 kcal, pak dnes zbude nejvýš/);
  await api('PUT', '/profile', { revision: (await api('GET', '/profile')).revision, profile });
});

await test('a filled in ingredient was in the pot when it was weighed', async () => {
  const { id } = await api('POST', '/meals', { key: newKey(), title: 'Omáčka', items: [item('rajčata', 1000, 200, 10, 40, 2)], flags: [], unknown: ['tajná směs'], portions: 4, cooked_grams: 1400 });
  await go(`/meals/${id}`);
  await button(/Doplnit „tajná směs“/).click();
  const grams = page.getByLabel('Hotové jídlo váží (g)');
  assert.equal(await grams.inputValue(), '1400');
  for (const [label, value] of [['Energie (kcal)', '10'], ['Tuky (g)', '1'], ['Bílkoviny (g)', '0'], ['Sacharidy (g)', '1']]) await page.getByLabel(label).last().fill(value);
  assert.equal(await grams.inputValue(), '1400');
  // Something else is another pot.
  await page.getByLabel('Gramy').first().fill('700');
  await until(async () => assert.equal(await grams.inputValue(), ''));
});

await test('a pasted recipe that is too long is not cut', async () => {
  await go('/recipes/new');
  const long = `${'mouka 100 g, '.repeat(250)}200 g másla`;
  await page.locator('#recipe-text').fill(long);
  await reads(/Text je moc dlouhý, o 26\d znaků/);
  await button('Přečíst').click();
  await settled();
  assert.equal(await page.locator('#recipe-text').inputValue(), long);
  assert.deepEqual(await drafts(), []);
  await page.locator('#recipe-text').fill('200 g másla');
  assert.doesNotMatch(await text(), /moc dlouhý/);
});

await test('a weighed pot is eaten by grams, and never more is offered than there is', async () => {
  const pot = { title: 'Guláš', items: [item('hovězí', 800, 1440, 160, 0, 80, 110), item('olej', 40, 360, 0, 0, 40), item('cibule', 400, 160, 4, 36, 0)], flags: [], portions: 6, cooked_grams: 1800 };
  await api('POST', '/meals', { key: newKey(), ...pot });
  await go('/again');
  await link(/Guláš/).first().click();
  await reads(/Vejde se nejvýš asi 180 g/);
  await page.getByLabel('Podle váhy').fill('150');
  await reads(/Až 13 g tuku/);
  assert.doesNotMatch(await text(), /Vejde se nejvýš/);
  await leaveBy(button('Zapsat', { exact: true }));
  assert.equal((await count(1))[0].portion, 0.5);
  await reads(/Zapsáno Guláš, půlka porce, 150 g/, '.just-written');
  await go(`/meals/${(await meals())[0].id}/portion`);
  await page.getByLabel('Podle váhy').fill('200');
  await button('Zapsat', { exact: true }).click();
  await count(2);
  await reads(/Zapsáno Guláš, 200 g/, '.just-written');
  await go('/again');
  await reads(/Guláš \| 200 g, /, '.again-list');
  await api('DELETE', `/meals/${(await meals())[0].id}`);

  const light = { title: 'Polévka', items: [item('zelenina', 400, 200, 8, 40, 2)], flags: [], portions: 2, cooked_grams: 500 };
  const soup = await api('POST', '/meals', { key: newKey(), ...light });
  await go(`/meals/${soup.id}/portion`);
  // More than the pot: the server would allow it, but there is no more.
  await page.getByLabel('Podle váhy').fill('4900');
  await page.locator('.advice').waitFor();
  await settled();
  assert.doesNotMatch(await text(), /Vejde se nejvýš|Vzít tolik/);
});

await test('a begun pot is among the quick meals and leaves the usual one there', async () => {
  const kind = { time: '12:10', meal: 'lunch' };
  for (const [title, times] of [['Rizoto', 5], ['Kaše', 3], ['Salát', 3], ['Rohlík', 3]]) {
    for (let ago = 1; ago <= times; ago++) await addEntry(-ago, kind.time, kind.meal, title, [item(title, 300, 300, 10, 50, 3)]);
  }
  const { id } = await api('POST', '/meals', { key: newKey(), title: 'Čočka', items: [item('čočka', 400, 1320, 96, 220, 4)], flags: [], portions: 4 });
  const quick = async () => {
    await fresh();
    await button('Jinak').click();
    const rows = await page.locator('dialog .again-list li').allInnerTexts();
    return rows.map((row) => row.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | '));
  };
  assert.deepEqual((await quick()).filter((row) => /Čočka/.test(row)), []);
  await api('POST', `/meals/${id}/eat`, { key: newKey(), date: day(-1), ...kind, portion: 1.5 });
  const rows = await quick();
  assert.equal(rows.length, 3);
  assert.match(rows[0], /^Rizoto/);
  assert.match(rows[2], /^Čočka \| .*Načatý hrnec, podle zápisů ještě 2,5 porce$/);
  // Two taps.
  await page.locator('dialog .again-list').getByRole('button', { name: /Čočka/ }).click();
  await until(async () => assert.equal((await entries()).length, 1));
  await api('POST', `/meals/${id}/eat`, { key: newKey(), date: day(-1), ...kind, portion: 1 });
  assert.deepEqual((await quick()).filter((row) => /hrnec/.test(row)), []);
});

await test('too much only with what was eaten before: it is shown first, not written by one tap', async () => {
  await api('POST', '/meals', { key: newKey(), title: 'Čočka', items: [item('čočka', 400, 1320, 96, 220, 32)], flags: [], portions: 4 });
  await go('/again');
  await page.locator('.again-list button.again').waitFor();
  const now = new Date();
  const time = `${String(now.getHours()).padStart(2, '0')}:${String(now.getMinutes()).padStart(2, '0')}`;
  await api('POST', '/entries', { key: newKey(), time, title: 'Vajíčka', flags: [], items: [item('vajíčka', 150, 220, 18, 1, 12)] });
  await go('/');
  await go('/again');
  await page.locator('.again-list a.again', { hasText: 'Čočka' }).click();
  await page.waitForURL(/portion$/);
  await reads(/Radši ne/);
});

await test('a photo waits for the signal; what was changed survives a reload', async () => {
  await go('/recipes/new');
  await page.locator('#recipe-text').fill('pro 2');
  await page.waitForTimeout(400);
  await go('/recipes/new');
  assert.equal(await page.locator('#recipe-text').inputValue(), 'pro 2');
  network.down = true;
  await choosePhoto(await photo({ hue: 100 }), 'Vyfotit recept');
  await reads(/Čeká na signál/);
  await link('Zpět').click();
  await reads(/Nové recepty/);
  network.down = false;
  await online();
  await reads(/zkontroluj a/, '#screen', 20_000);
  await page.locator('[data-focus^=recipe-]').click();
  await reads(/Sedí recept/);
  await page.getByLabel('Název jídla').fill('Moje rizoto');
  await page.waitForTimeout(500);
  await page.reload();
  await reads(/Sedí recept/);
  assert.equal(await page.getByLabel('Název jídla').inputValue(), 'Moje rizoto');
  await button('Uložit').click();
  await isSaved();
  assert.deepEqual((await meals()).map(({ title, portions }) => [title, portions]), [['Moje rizoto', 2]]);
});

await test('better values from an own food, another reading, throwing it away', async () => {
  await api('POST', '/foods', { name: 'rýže', per_100: { kcal: 300, protein: 6, carbs: 60, fat: 5, fat_high: 5, fiber: 1 }, flags: [], codes: [] });
  await readText('pro 2: 300 g kuřecích prsou, 100 g rýže');
  await reads(/Tvoje potravina „rýže“/);
  await button('Použít').click();
  await reads(/300 kcal, 5 g tuku/);
  assert.doesNotMatch(await text(), /Tvoje potravina/);
  await page.waitForTimeout(500);
  await page.reload();
  await reads(/300 kcal, 5 g tuku/);

  await page.getByLabel('Text receptu nebo poznámka').fill('pro 3: 300 g kuřecích prsou, 100 g rýže, 10 g másla');
  await button('Zkusit přesněji').click();
  await until(async () => assert.equal(await page.getByLabel('Na kolik porcí to je').inputValue(), '3'));

  await go('/');
  await page.locator('[data-focus^=recipe-]').click();
  await button('Zahodit recept').click();
  await dialogButton('Zahodit').click();
  await page.waitForURL(/again/);
  await until(async () => assert.deepEqual([(await drafts()).length, (await meals()).length], [0, 0]));
  await go('/');
  assert.doesNotMatch(await text(), /Nové recepty/);
});

await test('an ingredient with another name is not calmed by leaving its values as they are', async () => {
  await api('POST', '/foods', { name: 'rýže', per_100: { kcal: 300, protein: 6, carbs: 60, fat: 5, fat_high: 5, fiber: 1 }, flags: [], codes: [] });
  await readText('pro 2: 300 g cibule, 100 g rýže');
  const none = button('nic z toho');
  const isSaid = (said) => until(async () => assert.equal(await none.getAttribute('aria-pressed'), String(said)));
  await reads(/Tvoje potravina „rýže“/);
  await isSaid(true);
  await page.getByLabel('Název', { exact: true }).last().fill('slanina');
  await isSaid(false);
  await button('Nechat').click();
  await settled();
  await isSaid(false);
  await button('Uložit').click();
  await isSaved();
  assert.deepEqual((await meals()).map(({ flags, items }) => [flags, items[1].name]), [[null, 'slanina']]);
});

await end();
