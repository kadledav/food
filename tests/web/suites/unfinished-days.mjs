// Days with a hole in the overview: they are never a reason to praise the fat,
// to compare two weeks, or to say an average of one or two days.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, changeProfile, go, button, settled } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png`, fullPage: true }); };

const meal = (kcal, fat) => [item('jídlo', 400, kcal, 25, 60, fat)];
/** A whole day has two main meals. */
const whole = async (ago, fat) => {
  await addEntry(-ago, '08:00', 'breakfast', 'Kaše', meal(900, fat / 2));
  await addEntry(-ago, '12:00', 'lunch', 'Kuře s rýží', meal(900, fat / 2));
};
const onlyDinner = (ago, fat) => addEntry(-ago, '18:00', 'dinner', 'Smažený sýr', meal(1300, fat));
const empty = async () => {
  for (let ago = 0; ago <= 21; ago++) for (const { id } of (await api('GET', `/days/${day(-ago)}`)).entries) await api('DELETE', `/entries/${id}`);
};
const plain = (words) => words.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const card = async (name) => plain(await page.locator('.overview section').filter({ has: page.getByRole('heading', { name, exact: true }) }).innerText());
const show = async (length = 'Týden') => {
  await go('/x');
  await go('/overview');
  await button(length).click();
  await settled();
};
const lookBack = async () => { await show(); return card('Ohlédnutí za minulým týdnem'); };

/** How many days ago the last finished week ended. */
const sunday = ((new Date(`${day()}T12:00`).getDay() + 6) % 7) + 1;
const LESS = /Na den bylo v průměru o 10 g tuku míň než týden předtím\./;
const WITHIN = /Tuk se vešel do limitu každý ze 3 celých zapsaných dní\./;

await changeProfile({ manual: { kcal: 1800 }, diet: { enabled: true } });

await test('less fat than the week before is said of two weeks of whole days', async () => {
  for (const n of [0, 1, 2]) await whole(sunday + n, 30);
  for (const n of [7, 8, 9, 10]) await whole(sunday + n, 40);
  const words = await lookBack();
  assert.match(words, WITHIN);
  assert.match(words, LESS);
});

await test('one unfinished day in the week before: the weeks are not compared', async () => {
  await onlyDinner(sunday + 11, 20);
  const words = await lookBack();
  assert.match(words, WITHIN);
  assert.doesNotMatch(words, /míň|předtím/);
});

await test('unfinished days over the limit: nothing good is said about the fat', async () => {
  for (const { id } of (await api('GET', `/days/${day(-sunday - 11)}`)).entries) await api('DELETE', `/entries/${id}`);
  await onlyDinner(sunday + 3, 95);
  await onlyDinner(sunday + 4, 95);
  const words = await lookBack();
  assert.match(words, /Povedlo se/);
  assert.doesNotMatch(words.split('Zkus příště')[0], /[Tt]uk/);
  await shot('ohlednuti-neuplne-dny');
});

await test('a summary that does not know about unfinished days does not praise the fat either', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/summary')) return null;
    const { fat: { partly_over: _, ...fat }, ...summary } = JSON.parse(body);
    return JSON.stringify({ ...summary, fat, change: { fat: -10, energy: 0 } });
  };
  const words = await lookBack();
  network.rewrite = null;
  assert.match(words, /Povedlo se/);
  assert.doesNotMatch(words.split('Zkus příště')[0], /[Tt]uk/);
});

await test('the last 7 days have no average of one whole day', async () => {
  await empty();
  await whole(2, 10);
  await onlyDinner(3, 90);
  await onlyDinner(4, 70);
  await onlyDinner(5, 5);
  await show();
  const balance = await card('Posledních 7 dní');
  assert.match(balance, /Zapsaný celý je jen 1 den ze 7, průměr by nic neřekl\. Celý je den, kdy jsou zapsaná aspoň dvě hlavní jídla, třeba oběd i večeře, a všechno má hodnoty\./);
  assert.doesNotMatch(balance, /\d g|kcal/);
  assert.match(await card('Po dnech'), /\| Přes limit byly nejméně 2 dny ze 4 zapsaných\. \|/);
  assert.doesNotMatch(plain(await page.locator('.overview').innerText()), /Průměr|Všechny hodnoty|Z čeho byla energie/);
  await shot('tyden-jeden-cely-den');
});

await test('nor of two, and from three on it is there', async () => {
  await whole(6, 10);
  await show();
  assert.match(await card('Posledních 7 dní'), /Zapsané celé jsou jen 2 dny ze 7, průměr by nic neřekl\./);
  await whole(1, 40);
  await show();
  assert.match(await card('Posledních 7 dní'), /1 800 kcal \| 1 800 kcal \| Tuky\s20 g\slimit 50 g .*\| Tři celé dny, bez dneška\./);
});

await test('the only whole day is just out of the chart: nothing is said of the others', async () => {
  await empty();
  await whole(7, 10);
  await onlyDinner(2, 30);
  await onlyDinner(3, 30);
  await show();
  assert.match(await card('Posledních 7 dní'), /Zapsaný celý je jen 1 den ze 7/);
  assert.doesNotMatch(await card('Po dnech'), /limitu se|Přes limit/);
});

await test('a week of the quarter says that more days may have been over', async () => {
  await empty();
  for (const ago of [8, 9, 10]) await whole(ago, 20);
  for (const ago of [11, 12, 13]) await onlyDinner(ago, 90);
  await show('Čtvrt roku');
  const words = /3 celé dny ze 7, přes limit nejméně 3 dny ze 6 zapsaných/;
  assert.match(await card('Po týdnech'), words);
  await page.getByText('Po týdnech slovy').click();
  assert.match(await card('Po týdnech'), words);
});

await test('one whole day of a week in the quarter is told as one day, not as an average', async () => {
  await empty();
  await whole(8, 10);
  await onlyDinner(9, 90);
  await show('Čtvrt roku');
  const words = /jen 1 celý den ze 7, měl 10 g tuku a 1 800 kcal, přes limit nejméně 1 den ze 2 zapsaných/;
  assert.match(await card('Po týdnech'), words);
  assert.doesNotMatch(await card('Po týdnech'), /průměr 10/);
  await page.getByText('Po týdnech slovy').click();
  assert.match(await card('Po týdnech'), words);
});

/** What the look back says after three usual days and three others. */
const littleWords = async (dinners) => {
  await empty();
  for (const n of [4, 5, 6]) await whole(sunday + n, 30);
  for (const n of [0, 1, 2]) await dinners(sunday + n);
  await show('Měsíc');
  return card('Ohlédnutí za minulým týdnem');
};
const NOT_WRITTEN = 'Možná se jen něco nezapsalo\\. Jestli ne,';
const MORE = new RegExp(`${NOT_WRITTEN} klidně si dopřej víc, jídla má být dost\\.`);
const LEAN = new RegExp(`${NOT_WRITTEN} je to málo\\. Přidej něco netučného\\.`);
/** Nobody knows, so nothing is advised: the sentence ends the paragraph. */
const LITTLE = new RegExp(`${NOT_WRITTEN} je to málo\\.( \\||$)`);
const lines = (words) => words.trim().replace(/( \|)+$/, '');

await test('after dinners alone nobody knows, so nothing is advised', async () => {
  const words = await littleWords((ago) => addEntry(-ago, '18:00', 'dinner', 'Smažený sýr', meal(900, 90)));
  assert.match(words, /V týdnu je zapsaného hodně málo jídla\. /);
  assert.match(lines(words), LITTLE);
  await empty();
  for (const ago of [1, 2, 3]) await addEntry(-ago, '18:00', 'dinner', 'Smažený sýr', meal(900, 90));
  await show();
  const balance = await card('Posledních 7 dní');
  assert.match(balance, /Už 3 dny po sobě je zapsáno míň než 1 200 kcal\. /);
  assert.match(balance, LITTLE);
  await shot('malo-jidla-tucne-vecere');
});

await test('a dinner a day for a whole week: it is said that it would be little', async () => {
  await empty();
  for (let ago = 1; ago <= 7; ago++) await addEntry(-ago, '18:00', 'dinner', 'Polévka', meal(700, 5));
  await show();
  const balance = await card('Posledních 7 dní');
  assert.match(balance, /Už 7 dní po sobě je zapsáno míň než 1 200 kcal\. /);
  assert.match(balance, LITTLE);
});

const little = async (ago) => {
  await addEntry(-ago, '08:00', 'breakfast', 'Rohlík', meal(300, 3));
  await addEntry(-ago, '18:00', 'dinner', 'Polévka', meal(400, 5));
};

await test('whole days with little food: the advice stays also after a fatty day, for something lean', async () => {
  await empty();
  for (const ago of [1, 2, 3, 4, 5]) await little(ago);
  await whole(6, 51);
  await show();
  const balance = await card('Posledních 7 dní');
  assert.match(balance, /Už 5 dní po sobě je zapsáno míň než 1 200 kcal\. /);
  assert.match(balance, LEAN);
  await shot('malo-jidla-a-tucny-den');
});

await test('a fatty day after a week of little food: the look back advises something lean', async () => {
  await empty();
  for (const n of [0, 1, 2]) await little(sunday + n);
  await addEntry(0, '00:01', 'dinner', 'Smažený sýr', meal(900, 90));
  await show('Měsíc');
  assert.match(await card('Ohlédnutí za minulým týdnem'), LEAN);
});

await test('the week has one advice, the stronger of the two, and says it once', async () => {
  const count = (words) => words.split('Možná se jen něco nezapsalo').length - 1;
  // A fatty Monday of the last week, out of the last 7 days, and little food ever since.
  await empty();
  await whole(sunday + 6, 80);
  for (let ago = sunday + 5; ago >= 1; ago--) await little(ago);
  await show();
  assert.match(await card('Posledních 7 dní'), LEAN);
  assert.match(lines(await card('Ohlédnutí za minulým týdnem')), /zapsaného hodně málo jídla\.$/);
  assert.equal(count(plain(await page.locator('.overview').innerText())), 1);
  await show('Měsíc');
  assert.match(await card('Ohlédnutí za minulým týdnem'), LEAN);
  // Whichever of the two has it.
  let words = [];
  network.rewrite = (path, body) => {
    const said = { '/api/weeks': { low_days: 3, eat_more: words[0] }, '/api/summary': { eat_more: words[1] } };
    const found = Object.keys(said).find((one) => path.startsWith(one));
    return found ? JSON.stringify({ ...JSON.parse(body), ...said[found] }) : null;
  };
  for (const [now, then, expected] of [
    ['unsure', 'any', MORE], ['any', 'unsure', MORE], ['lean', 'any', LEAN], ['unsure', 'lean', LEAN], ['unsure', 'unsure', LITTLE],
  ]) {
    words = [now, then];
    await show();
    assert.match(await card('Posledních 7 dní'), expected, `${words}`);
    assert.equal(count(plain(await page.locator('.overview').innerText())), 1, `${words}`);
  }
  network.rewrite = null;
});

await test('whole lean days with little food: the advice is there', async () => {
  assert.match(await littleWords(little), /3 dny mají zapsaného hodně málo jídla\. /);
  assert.match(await card('Ohlédnutí za minulým týdnem'), MORE);
  await empty();
  for (const ago of [1, 2, 3]) await little(ago);
  await show();
  assert.match(await card('Posledních 7 dní'), MORE);
  // The notice comes first, then the averages of the whole days and how many they are.
  assert.match(await card('Posledních 7 dní'), /Už 3 dny po sobě je zapsáno míň než 1 200 kcal\. .*jídla má být dost\. \| Hodnota[\s|]+Průměr na den\sCíl \| Energie \| 2 929 kJ \/ \| 700 kcal \| 1 800 kcal \| Tuky\s8 g\slimit 50 g .*Z čeho byla energie \| tuk \d+ %,.*\| Tři celé dny, bez dneška\.$/);
  await shot('malo-jidla-prumery');
});

await test('two whole days of a week in the quarter are told by their exact sum', async () => {
  await empty();
  await addEntry(-8, '08:00', 'breakfast', 'Kaše', meal(700, 5));
  await addEntry(-8, '12:00', 'lunch', 'Kuře s rýží', meal(800, 5));
  await addEntry(-9, '08:00', 'breakfast', 'Kaše', meal(700, 5));
  await addEntry(-9, '12:00', 'lunch', 'Kuře s rýží', meal(801, 5));
  await show('Čtvrt roku');
  assert.match(await card('Po týdnech'), /jen 2 celé dny ze 7, dohromady měly 20 g tuku a 3 001 kcal/);
});

await test('a quarter kept by an older version without the sums is asked for anew', async () => {
  await go('/x');
  await page.evaluate(() => {
    const place = Object.keys(localStorage).find((name) => name.endsWith('.overview'));
    const kept = JSON.parse(localStorage.getItem(place));
    const { quarter } = kept['last-91'];
    for (const one of [quarter.all, ...quarter.weeks]) delete one.total;
    localStorage.setItem(place, JSON.stringify(kept));
  });
  await page.goto('about:blank');
  await show('Čtvrt roku');
  assert.match(await card('Po týdnech'), /3 001 kcal/);
});

await test('one written day is told as the only one', async () => {
  await empty();
  await onlyDinner(2, 90);
  for (const length of ['Týden', 'Měsíc', 'Čtvrt roku']) {
    await show(length);
    const fat = await card(length === 'Čtvrt roku' ? 'Po týdnech' : 'Po dnech');
    assert.match(fat, /Přes limit byl jediný zapsaný den\./, length);
    assert.doesNotMatch(fat, /1 zapsaných/, length);
  }
});

await end();
