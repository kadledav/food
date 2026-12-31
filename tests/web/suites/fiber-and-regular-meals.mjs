// "Vláknina a pravidelnost" in the overview, in "Co si dát" and on the paper for a doctor.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { item, start, YOGURT, newKey } from '../lib/world.mjs';

const { page, test, end, api, addEntry, changeProfile, go, text, network, settled } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name, where = page.locator('.nourishment')) => { if (SHOTS) await where.screenshot({ path: `${SHOTS}/${name}.png` }); };
const card = () => page.locator('.overview section', { hasText: 'Vláknina a pravidelnost' });
/** It is folded until somebody wants it. */
const unfold = () => page.locator('.nourishment > summary').click();
const cardText = async () => (await card().innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');

await changeProfile({ manual: { kcal: 1800 } });
const wholeDay = async (offset, breakfast = '07:30') => {
  await addEntry(offset, breakfast, 'breakfast', 'Rohlík s tvarohem', [item('rohlík', 150, 400, 20, 50, 4, 5, 2)]);
  await addEntry(offset, '12:10', 'lunch', 'Kuře s rýží', [item('kuře s rýží', 350, 650, 40, 70, 8, 10, 4)]);
  await addEntry(offset, '19:00', 'dinner', 'Těstoviny s rajčaty', [item('těstoviny', 350, 600, 20, 90, 7, 9, 6)]);
};

await test('few whole days say only that there will be something', async () => {
  await wholeDay(0);
  await wholeDay(-1);
  await go('/overview');
  assert.match(await text('.balance'), /Zapsaný celý je jen 1 den ze 7, průměr by nic neřekl\./);
  assert.equal(await card().count(), 0);
});

await test('numbers, one idea and nothing red', async () => {
  for (const offset of [-2, -3, -4, -5]) await wholeDay(offset);
  for (const offset of [-20, -21]) await addEntry(offset, '08:00', 'breakfast', 'Ovesná kaše s malinami', [item('kaše', 300, 380, 12, 55, 5, 6, 9)]);
  await go('/overview');
  await page.locator('.nourishment').waitFor();
  assert.match(await cardText(), /^Vláknina a pravidelnost \| Snídaně zapsaná v 5 z 5 dnů\.$/, 'folded');
  await shot('karta-sbalena');
  await unfold();
  const words = await cardText();
  // How much there was stands among the averages, and only there.
  assert.match(await text('.averages'), /Vláknina\s12 g\s25 g \| Bílkoviny\s80 g\s\d+ g/);
  assert.doesNotMatch(words, /průměr|Bílkoviny|cíl/);
  assert.match(words, /Snídaně zapsaná v 5 z 5 dnů\. \| Noc bez jídla trvá obvykle 12 a půl hodiny\./);
  assert.match(words, /Na zkoušku: „Ovesná kaše s malinami“ má 9 g vlákniny a nejvýš 6 g tuku\. \| Vlákninu přidávej postupně a k ní pij\./);
  await shot('karta');
  assert.match(words, /Odkud byla vláknina \| Těstoviny s rajčaty \| 30 g vlákniny, 5krát/);
  assert.match(words, /Nejdelší pauza mezi jídly: .+, 12:10 až 19:00\. \| Za 5 celých zapsaných dní bez dneška, podle časů v zápisu\./);
  // The same days as at the top, also when the first one is just out of the chart.
  await wholeDay(-7);
  await go('/overview');
  await page.locator('.nourishment').waitFor();
  await unfold();
  assert.match(await text('.balance'), /Šest celých dní, bez dneška/);
  assert.match(await cardText(), /Snídaně zapsaná v 6 ze 6 dnů/);
  for (const { id } of (await api('GET', `/days/${day(-7)}`)).entries) await api('DELETE', `/entries/${id}`);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true);
});

await test('the paper for a doctor has the numbers and no idea', async () => {
  await go('/report');
  await page.locator('.paper').waitFor();
  const words = await text('.paper');
  assert.match(words, /Průměr celých dnů: vláknina 12 g, cíl 25 g; bílkoviny 80 g, cíl \d+ g\./);
  assert.match(words, /Noc bez jídla obvykle 12,5 h, nad 12 h 4 ze 4 nocí\. Nejdelší pauza mezi jídly 6,8 h/);
  assert.ok(!/Na zkoušku|postupně/.test(words));
  await shot('zprava', page.locator('.paper section', { hasText: 'Vláknina a pravidelnost' }));
});

await test('food rich in fiber says so in the suggestions', async () => {
  // Today has room for it only when it is empty.
  for (const { id } of (await api('GET', `/days/${day()}`)).entries) await api('DELETE', `/entries/${id}`);
  await go('/suggestions/breakfast');
  await page.getByText('Ovesná kaše s malinami').waitFor();
  const row = (await page.locator('.again', { hasText: 'Ovesná kaše' }).innerText()).replace(/\u00a0/g, ' ');
  assert.match(row, /9 g vlákniny/);
  assert.ok(!/vlákniny/.test(await page.locator('.again', { hasText: 'Rohlík' }).innerText()));
});

await test('a package without fiber makes it the least there was', async () => {
  await api('GET', `/barcodes/${YOGURT}`);
  for (const offset of [-1, -2, -3]) {
    await api('POST', '/entries', { key: newKey(), date: day(offset), time: '15:00', meal: 'afternoon_snack', items: [{ code: YOGURT, grams: 150 }] });
  }
  await go('/overview');
  await page.locator('.nourishment').waitFor();
  await unfold();
  const words = await cardText();
  assert.match(await text('.averages'), /Vláknina\saspoň 12 g\s25 g .*„Aspoň“ má hodnota, kterou některé jídlo neuvádí\./);
  await page.getByLabel('Hodnota v grafu').selectOption('Vláknina');
  assert.match(await text('.course'), /U 1 potraviny vláknina není uvedená, mohlo jí být víc\./);
  assert.ok(!/Na zkoušku/.test(words), 'nobody knows that it is little');
  await shot('karta-aspon');
});

await test('it is there without a signal', async () => {
  network.down = true;
  await page.evaluate(() => { location.hash = '#/'; });
  await page.locator('.left').waitFor();
  await page.evaluate(() => { location.hash = '#/overview'; });
  await page.locator('.nourishment').waitFor();
  assert.match(await text('.averages'), /Vláknina\saspoň 12 g/);
  network.down = false;
});

await test('after too little food nothing about the night, no idea', async () => {
  for (const offset of [-1, -2, -3]) {
    for (const { id } of (await api('GET', `/days/${day(offset)}`)).entries) await api('DELETE', `/entries/${id}`);
    await addEntry(offset, '08:00', 'breakfast', 'Rohlík', [item('rohlík', 60, 200, 5, 30, 1, 1, 1)]);
    await addEntry(offset, '18:00', 'dinner', 'Polévka', [item('polévka', 300, 250, 8, 30, 4, 5, 2)]);
  }
  await go('/overview');
  await page.locator('.nourishment').waitFor();
  await settled();
  const words = await cardText();
  assert.ok(!/Noc|Na zkoušku|pauza/.test(words), words);
  assert.match(await text('.overview'), /klidně si dopřej víc/);
});

await end();
