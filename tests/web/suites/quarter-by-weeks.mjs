// A quarter of a year in the overview: bars by weeks, averages that never look
// better than the diary allows, and what stands where around them.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, addEntry, changeProfile, go, button, reads, text, settled, onAnotherPhone } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name, where = page) => { if (SHOTS) await where.screenshot({ path: `${SHOTS}/${name}.png`, fullPage: true }); };

const meal = (kcal, fat) => [item('jídlo', 400, kcal, 25, 60, fat)];
/** A whole day has two main meals. */
const wholeDay = async (ago, kcal, fat, dinner = 'Těstoviny') => {
  await addEntry(-ago, '12:00', 'lunch', 'Kuře s rýží', meal(kcal / 2, fat / 2));
  await addEntry(-ago, '18:30', 'dinner', dinner, meal(kcal / 2, fat / 2));
};
const card = (name) => page.locator('.overview section').filter({ has: page.getByRole('heading', { name, exact: true }) });
const cardText = async (name) => (await card(name).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
/** Until the card says it. */
const says = (name, pattern) => until(async () => assert.match(await cardText(name), pattern));
/** "14. 12." of a day so many days ago. */
const short = (ago) => { const [, month, date] = day(-ago).split('-').map(Number); return `${date}. ${month}.`; };
const earlier = () => page.getByRole('button', { name: 'Dřívější období' });

await changeProfile({ manual: { kcal: 1800 } });

await test('an empty diary says that nothing is there', async () => {
  await go('/overview');
  await button('Čtvrt roku').click();
  await reads(/Zatím tu není žádný zapsaný den, který už skončil\./);
  await earlier().click();
  await reads(/V tomhle období není nic zapsané\./);
});

await test('only today: it is said that it does not count yet', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Rohlík', meal(300, 4));
  await go('/x');
  await go('/overview');
  await button('Čtvrt roku').click();
  await reads(/Dnešek se počítá, až skončí/);
  assert.doesNotMatch(await text(), /Průměr|Do limitu|není nic zapsané/);
});

await test('two whole days are no average', async () => {
  await wholeDay(30, 1800, 30);
  await wholeDay(31, 1800, 30);
  await go('/x');
  await go('/overview');
  await button('Čtvrt roku').click();
  await says('Tuk', /Zapsané celé jsou jen 2 dny z 90, průměr by nic neřekl\./);
  assert.doesNotMatch(await cardText('Tuk'), /Průměr celých/);
  assert.match(await cardText('Tuk'), /Otazník znamená, že má jen jeden nebo dva celé dny\. Kde sloupec chybí, tam není žádný celý den\./);
});

for (let ago = 1; ago <= 20; ago++) {
  if (ago === 3) await addEntry(-ago, '12:00', 'lunch', 'Polévka', meal(200, 5));
  else if (ago === 4) await addEntry(-ago, '18:00', 'dinner', 'Smažený sýr', meal(900, 90));
  else await wholeDay(ago, 1800, ago === 5 ? 80 : 40);
}
for (let ago = 95; ago <= 100; ago++) await wholeDay(ago, 2100, 60);
for (let ago = 0; ago <= 170; ago += 5) await api('PUT', `/weights/${day(-ago)}`, { kg: Math.round((70 + ago * 0.03) * 10) / 10 });

await test('the week is first, a quarter one tap away', async () => {
  await go('/x');
  await go('/overview');
  await reads(/Posledních 7 dní/);
  assert.deepEqual(await page.locator('.periods > button').allInnerTexts(), ['Týden', 'Měsíc', 'Čtvrt roku']);
  assert.equal(await page.locator('.periods [aria-pressed="true"]').innerText(), 'Týden');
  await button('Čtvrt roku').click();
  await says('Tuk', /Průměr/);
  assert.equal(await page.locator('.balance').count(), 0);
});

await test('the average is of whole days, and it says of how many', async () => {
  const fat = await cardText('Tuk');
  // The day with only a soup would make it 39 g.
  assert.match(fat, /^Tuk \| Průměr celých dní je 41 g na den, limit 50 g\. Přes limit byly nejméně 2 dny ze 22 zapsaných\. \| Průměr stojí na 20 celých dnech z 90\. Dny bez zápisu a neúplné v něm nejsou\./);
  assert.match(await cardText('Energie'), /Průměr 20 celých dní je 1 800 kcal na den, cíl 1 800 kcal\./);
});

await test('13 weeks; the last one is chosen and told in words', async () => {
  const bars = card('Tuk').locator('.chart rect:not(.chart-chosen)');
  assert.equal(await bars.count(), 4);
  assert.equal(await card('Tuk').locator('.chart text', { hasText: '?' }).count(), 1);
  const words = await cardText('Tuk');
  assert.ok(words.includes(`${short(6)} až ${short(0)} průměr 50 g tuku na den a 1 800 kcal, 4 celé dny ze 6, přes limit nejméně 2 dny ze 6 zapsaných`), words);
});

await test('for a screen reader: a picture with its words, and all weeks in a list', async () => {
  const charts = page.locator('.chart-columns');
  assert.equal(await charts.first().getAttribute('role'), 'img');
  assert.match(await charts.first().getAttribute('aria-label'), /^Tuk po týdnech, limit 50\u00a0g\. Průměr celých dní je 41\u00a0g na den.* z\u00a090\./);
  assert.match(await charts.nth(1).getAttribute('aria-label'), /^Energie po týdnech, cíl 1\u00a0800\u00a0kcal\. Průměr/);
  await page.getByText('Po týdnech slovy').click();
  const lines = await card('Energie').locator('.again-list > li').allInnerTexts();
  assert.equal(lines.length, 13);
  const plain = lines.map((line) => line.replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | '));
  assert.match(plain[4], /jen 2 celé dny ze 7, dohromady měly 60 g tuku a 3 600 kcal$/);
  assert.match(plain[6], /nic zapsaného$/);
});

await test('the month keeps to whole days too, by the same words', async () => {
  await go('/x');
  await go('/overview');
  await button('Měsíc').click();
  await says('Tuk', /^Tuk \| Průměr celých dní je 42 g na den, limit 50 g\. Přes limit byly nejméně 2 dny ze 20 zapsaných\. \| Průměr stojí na 18 celých dnech ze 29\. Dny bez zápisu a neúplné v něm nejsou\. Dnešek se počítá, až skončí\. \|/);
  await says('Energie', /Průměr 18 celých dní je 1 800 kcal na den, cíl 1 800 kcal\./);
  assert.match(await page.locator('.chart-columns').first().getAttribute('aria-label'), /stojí na 18 celých dnech/);
  await shot('mesic-402-svetly');
  await page.getByText('Po dnech slovy').click();
  const lines = await card('Energie').locator('.again-list > li').allInnerTexts();
  assert.deepEqual(lines.filter((line) => /neúplný den/.test(line)).map((line) => /(\d+) z/.exec(line)[1]), ['5', '90']);
});

await test('neither the week nor the month calls unknown days good ones', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/statistics')) return null;
    const { all, days, ...rest } = JSON.parse(body);
    return JSON.stringify({ ...rest, days: days.map((one) => ({ ...one, fat_high: Math.min(one.fat_high, 40) })), all: { ...all, over: 0 } });
  };
  for (const length of ['Týden', 'Měsíc']) {
    await go('/x');
    await go('/overview');
    await button(length).click();
    await says('Tuk', /Do limitu se vešel každý celý den, u neúplných se to neví\./);
    assert.doesNotMatch(await text('.overview'), /vešel každý den|každý zapsaný den/);
  }
  network.rewrite = null;
});

await test('what an older version of the app has kept is asked for anew', async () => {
  await go('/x');
  await page.evaluate(() => {
    const place = Object.keys(localStorage).find((name) => name.endsWith('.overview'));
    const kept = JSON.parse(localStorage.getItem(place));
    for (const one of Object.values(kept)) if (one?.statistics) { delete one.statistics.all; one.statistics.average = { fat_high: 1, kcal: 1 }; }
    localStorage.setItem(place, JSON.stringify(kept));
  });
  await page.goto('about:blank');
  await go('/overview');
  await reads(/Posledních 7 dní/);
  await says('Tuk', /Přes limit byly nejméně 2 dny ze 6 zapsaných\./);
});

await test('a tap on the chart chooses a week, and it opens by days', async () => {
  await button('Čtvrt roku').click();
  await says('Tuk', /41 g na den/);
  const chart = page.locator('.chart-columns').first();
  await chart.scrollIntoViewIfNeeded();
  const { width, height } = await chart.boundingBox();
  await chart.click({ position: { x: (width / 13) * 11.5, y: height / 2 } });
  await says('Tuk', new RegExp(`${short(13)} až ${short(7)} průměr 40 g tuku na den a`.replaceAll('.', '\\.')));
  // The other chart shows the same one.
  assert.equal(await page.locator('.chart-chosen').count(), 2);
  const places = await page.locator('.chart-chosen').evaluateAll((all) => all.map((one) => one.getAttribute('x')));
  assert.equal(places[0], places[1]);
  await page.getByRole('button', { name: /^Otevřít týden/ }).click();
  await until(async () => assert.equal(await page.locator('.periods [aria-pressed="true"]').innerText(), 'Týden'));
  assert.equal((await page.locator('.period p').innerText()).replace(/\u00a0/g, ' '), `${short(13)} až ${short(7)}`);
  assert.equal(await page.evaluate(() => document.activeElement.textContent), 'Týden');
  await says('Tuk', /Průměr celých dní je 40 g/);
});

await test('the arrow goes a quarter back, the weight goes with it', async () => {
  await go('/x');
  await go('/overview');
  await button('Čtvrt roku').click();
  await says('Váha', /po vyhlazení výkyvů/);
  await earlier().click();
  await says('Tuk', /Průměr celých dní je 60 g na den, limit 50 g\. Přes limit bylo 6 dní ze 6 zapsaných\. \| Průměr stojí na 6 celých dnech z 91\./);
  await until(async () => assert.equal(await card('Tuk').locator('.chart-over').count(), 2));
  assert.match(await cardText('Tuk'), /průměr 60 g tuku na den \(přes limit\) a 2 100 kcal, 3 celé dny ze 7, přes limit 3 dny/);
  await says('Váha', /Po vyhlazení výkyvů 75,\d kg na začátku a 7[23](,\d)? kg na konci, o 2(,\d)? kg míň\./);
  assert.doesNotMatch(await cardText('Váha'), /Za týden|při stejném tempu/);
  await shot('ctvrt-roku-zpet');
  await page.getByRole('button', { name: 'Pozdější období' }).click();
  await says('Tuk', /41 g na den/);
  await says('Váha', /Za týden/);
  assert.equal(await page.locator('[data-focus="later"]').isDisabled(), true);
});

await test('no day over the limit is praised only when all of them are whole', async () => {
  let written = 0;
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/quarters')) return null;
    const quarter = JSON.parse(body);
    return JSON.stringify({ ...quarter, all: { ...quarter.all, over: 0, written } });
  };
  for (const [days, words] of [[22, 'Do limitu se vešel každý celý den, u neúplných se to neví.'], [20, 'Do limitu se vešel každý zapsaný den.']]) {
    written = days;
    await go('/x');
    await go('/overview');
    await button('Čtvrt roku').click();
    await until(async () => assert.ok((await cardText('Tuk')).includes(words), words));
  }
  network.rewrite = null;
});

await test('without the diet nothing is over anything', async () => {
  await changeProfile({ diet: { enabled: false } });
  await go('/x');
  await go('/overview');
  await button('Čtvrt roku').click();
  await says('Tuk', /Průměr celých dní je 41 g na den, cíl \d+ g\. \| Průměr stojí/);
  assert.doesNotMatch(await text(), /limit/);
  await changeProfile({ diet: { enabled: true } });
});

await test('without a signal the last quarter is still known', async () => {
  await go('/x');
  await go('/overview');
  await button('Čtvrt roku').click();
  await says('Tuk', /limit 50 g/);
  network.down = true;
  await go('/');
  await go('/overview');
  await button('Čtvrt roku').click();
  await reads(/Bez signálu\. Tohle je poslední známý stav\./);
  assert.match(await cardText('Tuk'), /41 g na den/);
  network.down = false;
});

await test('the last seven days and the last week of the calendar are told apart by their days', async () => {
  await go('/x');
  await go('/overview');
  await page.locator('.week').waitFor();
  await settled();
  const heading = async (where) => (await page.locator(`${where} .heading`).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
  assert.match(await heading('.balance'), new RegExp(`^Posledních 7 dní \\| \\p{L}{2} ${short(7)} až \\p{L}{2} ${short(1)}$`.replaceAll('. ', '\\. '), 'u'));
  assert.match(await heading('.week'), /^Ohlédnutí za minulým týdnem \| po \d+\. \d+\. až ne \d+\. \d+\.$/);
});

await test('nothing repeats before troubles: that stays at the end', async () => {
  const names = (await page.locator('.overview h2').allInnerTexts());
  assert.equal(names.at(-1), 'Co se opakuje před potížemi');
});

await test('what repeats before troubles stands under the weight, over the energy', async () => {
  for (const ago of [22, 25, 28, 33, 36, 39, 42, 45]) {
    const { id } = await addEntry(-ago, '18:30', 'dinner', 'Smažený sýr', meal(900, 45), ['fried']);
    await api('POST', `/entries/${id}/trouble`, { key: newKey() });
  }
  await go('/x');
  await go('/overview');
  await button(/^Smažený sýr: 8krát/).waitFor();
  await settled();
  for (const length of ['Týden', 'Čtvrt roku']) {
    await button(length).click();
    await settled();
    const names = await page.locator('.overview h2').allInnerTexts();
    const at = names.indexOf('Co se opakuje před potížemi');
    assert.ok(names.indexOf('Váha') < at && at < names.indexOf('Energie'), names.join());
    assert.equal(names.filter((name) => name === 'Co se opakuje před potížemi').length, 1);
  }
});

for (const [name, viewport, large, colorScheme] of [
  ['402-svetly', { width: 402, height: 874 }, false, 'light'], ['402-tmavy', { width: 402, height: 874 }, false, 'dark'],
  ['320-svetly', { width: 320, height: 568 }, false, 'light'], ['320-tmavy', { width: 320, height: 568 }, false, 'dark'],
  ['320-pismo-200', { width: 320, height: 568 }, true, 'light'], ['320-pismo-200-tmavy', { width: 320, height: 568 }, true, 'dark'],
]) {
  await test(`nothing is cut off: ${name}`, async () => {
    await onAnotherPhone({ viewport, colorScheme }, async (other) => {
      if (large) {
        await other.route('**/css/app.css', async (route) => {
          const answer = await route.fetch();
          route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 200%').replace('font: -apple-system-body;', '') });
        });
        await other.goto('about:blank');
      }
      for (const length of ['Týden', 'Čtvrt roku']) {
        await go('/x', other);
        await go('/overview', other);
        await button(length, {}, other).click();
        await other.locator('.chart-columns svg').first().waitFor();
        await settled(other);
        const wide = await other.evaluate(() => [document.documentElement.scrollWidth - innerWidth,
          ...[...document.querySelectorAll('.overview h2, .overview p, .overview button, .overview span, .overview small, .chart text')]
            .filter((one) => { const { left, right, width } = one.getBoundingClientRect(); return width > 0 && (left < -0.5 || right > innerWidth + 0.5); })
            .map((one) => one.textContent)]);
        assert.deepEqual(wide, [0]);
        // The dates under the bars do not touch.
        const gaps = await other.evaluate(() => [...document.querySelectorAll('.chart-columns')].flatMap((chart) => {
          const names = [...chart.querySelectorAll('text.chart-name')].filter((one) => one.textContent !== '?').map((one) => one.getBoundingClientRect());
          return names.slice(1).map(({ left }, index) => left - names[index].right);
        }));
        assert.ok(Math.min(...gaps) > 0, `${length}: ${gaps}`);
        const ends = await other.evaluate(() => [...document.querySelectorAll('.chart-course')].flatMap((chart) => {
          const [first, last] = [...chart.querySelectorAll('text.chart-name')].slice(-2).map((one) => one.getBoundingClientRect());
          return first.right < last.left || first.bottom <= last.top + 1 ? [] : [`${first.right} and ${last.left}`];
        }));
        assert.deepEqual(ends, [], 'the dates under the weight');
        await shot(`${length === 'Týden' ? 'tyden' : 'ctvrt-roku'}-${name}`, other);
      }
    });
  });
}

await end();
