// The sentence that says when not to wait: at every strong trouble, at once,
// also without a signal, and never in the way.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, troubles, entries, addEntry, startOver, fresh, setHidden, pickPhoto, photo, go, button, dialogButton, settled, noDialog, onAnotherPhone } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
const said = (where = '') => page.locator(`${where} .calling`);
const words = async (where) => (await said(where).innerText()).replace(/[\u00a0,]/g, ' ').replace(/\s+/g, ' ');
const RIGHT = 'Nečekej a volej 155 nebo 112 když máš aspoň jedno z toho: náhlá prudká bolest bolest do zad se zvracením horečka nebo zimnice žloutne ti kůže nebo oči '
  + 'Hned k lékaři nebo na pohotovost když máš aspoň jedno z toho: bolest déle než půl hodiny bolest se zvracením neudržíš ani vodu tmavá moč a světlá stolice';
/** So long it has to be on the screen before it counts as seen. */
const READ_MS = 2200;
/** What the day says about the same once it was seen there. */
const FOLDED = 'Nečekej a volej 155 nebo 112 Kdy?';
/** Is it whole on the screen? */
const isSeen = (locator) => locator.evaluate((element) => {
  const { top, bottom } = element.getBoundingClientRect();
  return top >= 0 && bottom <= innerHeight;
});

const isOver = async (upper, lower) => {
  const [above, below] = await Promise.all([upper, lower].map((one) => one.evaluate((element) => element.getBoundingClientRect().toJSON())));
  return above.top >= 0 && above.bottom <= below.top;
};

/** Hours ago as the server takes it. */
const ago = (hours) => {
  const then = new Date(Date.now() - hours * 3_600_000);
  return { date: then.toLocaleDateString('sv'), time: then.toTimeString().slice(0, 5) };
};

/** "Není mi po jídle dobře", without a meal unless one is chosen. */
const openSheet = async () => {
  await button('Jinak').click();
  await button('Potíže', { exact: true }).click();
  await page.locator('dialog .from').waitFor();
};
const notNow = () => button('Změnit čas').click();
const dateOfIt = () => page.getByLabel('Kdy', { exact: true });
const writeAlone = async () => {
  // Nobody has to say that nothing is known.
  await dialogButton('Zapsat').click();
};

await startOver();
/** No troubles of the last days. */
const clear = async () => {
  for (const offset of [0, -1, -2, -3, -4, -5, -6, -7]) {
    const { entries, troubles: alone } = await api('GET', `/days/${day(offset)}`);
    for (const { id } of alone) await api('DELETE', `/troubles/${id}`);
    for (const { trouble } of entries) if (trouble) await api('DELETE', `/troubles/${trouble.id}`);
  }
};
const meal = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [item('kuře', 150, 200, 40, 0, 3, 6)]);

await test('at a meal it comes with the strongest one and without a signal', async () => {
  await go(`/entries/${day()}/${meal.id}`);
  network.down = true;
  await button('Nesedlo mi to').click();
  await button('dost').click();
  await until(async () => assert.equal(await button('dost').getAttribute('aria-pressed'), 'true'));
  assert.equal(await said().count(), 0);
  await button('hodně').click();
  await said('.upset').waitFor();
  assert.equal(await words('.upset'), RIGHT);
  await until(async () => assert.ok(await isOver(said('.upset'), page.locator('.bar')), 'all of it is on the screen, over the bar'));
  assert.equal(await page.locator('dialog').count(), 0, 'no window');
  assert.equal((await page.locator('#announced').textContent()).replace(/[\u00a0]/g, ' ').replace(/[.,]/g, ''), RIGHT, 'the same is said aloud');
  assert.deepEqual(await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getAttribute('href'))), ['tel:155', 'tel:112']);
  for (const { width, height } of await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()))) {
    assert.ok(width >= 44 && height >= 44, `${width} x ${height}`);
  }
  // The way to the server is under it, so that the numbers are not pushed away.
  await page.locator('.upset .sending').waitFor({ timeout: 20_000 });
  assert.ok(await page.evaluate(() => document.querySelector('.calling').getBoundingClientRect().bottom <= document.querySelector('.upset .sending').getBoundingClientRect().top));
  await shot('jidlo-hned');
  await said().scrollIntoViewIfNeeded();
  await shot('jidlo');
  network.down = false;
  await until(async () => assert.equal((await api('GET', `/entries/${meal.id}`)).trouble?.strength, 3), 40_000);
});

await test('without a meal it does not hold up the writing', async () => {
  await go('/');
  await openSheet();
  await button('hodně').click();
  await said('dialog').waitFor();
  assert.equal(await words('dialog'), RIGHT);
  await settled();
  await shot('list');
  assert.ok(await isSeen(dialogButton('Zapsat')), 'the button to write it down is on the screen');
  assert.ok(await isOver(said('dialog'), dialogButton('Zapsat')), 'and does not hide what to do');
  await button('trochu').click();
  assert.equal(await said('dialog').count(), 0);
  await button('hodně').click();
  await writeAlone();
  await noDialog();
  await until(async () => assert.equal((await troubles())[0]?.strength, 3));
  await said('.day').waitFor();
  assert.equal(await words('.day'), RIGHT, 'once, however many troubles there are');
  await shot('den');
});

await test('written without a signal it stays on the day, with the strength', async () => {
  await clear();
  await go('/');
  await page.locator('.left').waitFor();
  assert.equal(await said().count(), 0);
  network.down = true;
  await openSheet();
  await button('hodně').click();
  await writeAlone();
  await noDialog();
  await said('.day').waitFor({ timeout: 3000 });
  assert.equal(await words('.day'), RIGHT);
  const row = page.locator('.queued', { hasText: 'Potíže' });
  await row.waitFor();
  assert.match(await row.innerText(), /hodně/);
  await shot('den-bez-signalu');
  // Also after the app was closed.
  await sleep(READ_MS);
  await page.evaluate(() => { location.hash = '#/overview'; });
  await page.locator('.overview').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await said('.day').waitFor();
  network.down = false;
  await until(async () => assert.equal((await troubles())[0]?.strength, 3), 40_000);
  await until(async () => assert.equal(await page.locator('.queued').count(), 0));
  assert.equal(await words('.day'), FOLDED, 'it was seen, and that it has only now got to the server is nothing new');
});

await test('after a meal the box is there before it is chosen, and the day has it without a signal', async () => {
  await clear();
  await go('/');
  network.down = true;
  await openSheet();
  await button('dost').click();
  assert.equal(await said('dialog').count(), 0);
  await button('hodně').click();
  await said('dialog').waitFor({ timeout: 3000 });
  assert.equal(await words('dialog'), RIGHT);
  assert.match(await page.locator('#announced').textContent(), /Nečekej/);
  await page.locator('.from button', { hasText: 'Kuře s rýží' }).click();
  assert.equal(await words('dialog'), RIGHT, 'choosing the meal does not take it away');
  await dialogButton('Zapsat').click();
  await noDialog();
  await said('.day').waitFor({ timeout: 3000 });
  assert.equal(await words('.day'), RIGHT);
  await go(`/entries/${day()}/${meal.id}`);
  await said('.upset').waitFor({ timeout: 3000 });
  network.down = false;
  await until(async () => assert.equal((await api('GET', `/entries/${meal.id}`)).trouble?.strength, 3), 40_000);
  assert.deepEqual(await troubles(), []);
});

await test('seen once it is one line, so that a new meal is not pushed away', async () => {
  await clear();
  await go('/');
  await openSheet();
  await button('hodně').click();
  await writeAlone();
  await noDialog();
  await said('.day').waitFor();
  await until(async () => assert.equal((await troubles())[0]?.strength, 3));
  assert.equal(await words('.day'), RIGHT);
  // Reading it takes as long as it takes: the day is loaded meanwhile again.
  await settled();
  assert.equal(await words('.day'), RIGHT);
  await sleep(READ_MS);
  await pickPhoto(await photo());
  await button('Zapsat', { exact: true }).click();
  await page.locator('.meal.counting').first().waitFor();
  await until(async () => assert.equal(await words('.day'), FOLDED));
  await page.evaluate(() => scrollTo(0, 0));
  assert.ok(await isSeen(page.locator('.meals .meal').first()), 'the new meal is on the screen');
  await until(async () => {
    const { x, width, height } = await said('.day').evaluate((box) => box.getBoundingClientRect().toJSON());
    assert.ok(height < 70, 'one line');
    assert.ok(x > 10 && x + width < await page.evaluate(() => innerWidth) - 10, 'in line with the rest');
  });
  await shot('den-sbaleny');
  assert.deepEqual(await page.locator('.day .calling a').evaluateAll((all) => all.map((one) => one.getAttribute('href'))), ['tel:155', 'tel:112']);
  const sizes = await page.locator('.day .calling :is(a, button)').evaluateAll((all) => all.map((one) => one.getBoundingClientRect()).map(({ width, height }) => [width, height]));
  assert.equal(sizes.length, 3);
  assert.ok(sizes.flat().every((size) => size >= 44), JSON.stringify(sizes));
  await button('Kdy volat 155 nebo 112').click();
  assert.equal(await words('.day'), RIGHT);
  // The next day of the app begins with the line again, and what is said again opens it.
  await fresh();
  await until(async () => assert.equal(await words('.day'), FOLDED));
  await openSheet();
  await button('hodně', { exact: true }).click();
  await writeAlone();
  await noDialog();
  await until(async () => assert.equal(await words('.day'), RIGHT));
  // Away from the app and back: only a look at it is not enough.
  await setHidden(true);
  await setHidden(false);
  assert.equal(await words('.day'), RIGHT);
  await sleep(READ_MS);
  await setHidden(true);
  await setHidden(false);
  await until(async () => assert.equal(await words('.day'), FOLDED));
  // Another phone has not shown it yet.
  await onAnotherPhone({}, async (other) => {
    await go('/', other);
    await other.locator('.day .calling ul').first().waitFor();
  });
  for (const { id } of await entries()) if (id !== meal.id) await api('DELETE', `/entries/${id}`);
});

const mark = (entry, about) => api('POST', `/entries/${entry.id}/trouble`, { key: newKey(), ...about });
const write = (moment, about) => api('POST', '/troubles', { key: newKey(), ...moment, ...about });

await test('a new one from another phone is whole, whatever was seen or sent here before', async () => {
  await clear();
  await write(ago(1), { strength: 3 });
  await go('/');
  await said('.day').waitFor();
  assert.equal(await words('.day'), RIGHT);
  await sleep(READ_MS);
  await setHidden(true);
  await setHidden(false);
  await until(async () => assert.equal(await words('.day'), FOLDED));
  await write(ago(0), { strength: 3 });
  // This phone sends something of its own before it knows about that one.
  await openSheet();
  await button('trochu').click();
  await writeAlone();
  await noDialog();
  await until(async () => assert.equal((await troubles()).filter(({ strength }) => strength === 1).length, 1));
  await until(async () => assert.equal(await words('.day'), RIGHT));
});

await test('at a marked meal it is on the day too', async () => {
  await clear();
  await mark(meal, { strength: 2 });
  await go('/');
  await page.locator('.day', { hasText: 'Nesedlo mi to' }).waitFor();
  assert.equal(await said().count(), 0);
  await clear();
  await mark(meal, { strength: 3 });
  await go('/');
  await said('.day').waitFor();
  assert.equal(await words('.day'), RIGHT);

  // A day clearly in the past is only written down.
  const old = await addEntry(-300, '12:00', 'lunch', 'Dávná polévka', [item('polévka', 300, 100, 4, 10, 2, 3)]);
  await clear();
  await mark(old, { strength: 3 });
  await go(`/entries/${old.date}/${old.id}`);
  await button('hodně').waitFor();
  assert.equal(await said().count(), 0, 'a record of the last year');
  await go(`/day/${old.date}`);
  await page.locator('.meal', { hasText: 'Dávná polévka' }).waitFor();
  assert.equal(await said().count(), 0);
  await go('/');
  assert.equal(await said().count(), 0);
});

const lunch = await addEntry(-1, '12:00', 'lunch', 'Včerejší oběd', [item('oběd', 300, 400, 20, 40, 9, 12)]);

await test('the longest pain: tapped now it is there, whatever its time is, and today too', async () => {
  await clear();
  await go('/');
  await go(`/entries/${lunch.date}/${lunch.id}`);
  await button('Nesedlo mi to').click();
  network.down = true;
  await button('hodně').click();
  await said('.upset').waitFor({ timeout: 3000 });
  assert.match(await page.locator('#announced').textContent(), /Nečekej/);
  await page.evaluate(() => { location.hash = '#/'; });
  await said('.day').waitFor({ timeout: 3000 });
  network.down = false;
  await until(async () => assert.equal((await api('GET', `/entries/${lunch.id}`)).trouble?.strength, 3), 40_000);
  await go('/');
  await said('.day').waitFor();
  await go(`/entries/${lunch.date}/${lunch.id}`);
  await said('.upset').waitFor();
  // Less than that now: nothing more is said.
  await button('dost').click();
  await until(async () => assert.equal((await api('GET', `/entries/${lunch.id}`)).trouble?.strength, 2));
  await page.evaluate(() => { location.hash = '#/'; });
  await page.locator('.left').waitFor();
  await until(async () => assert.equal(await said().count(), 0));

  // Without a meal, begun yesterday and five days ago.
  for (const offset of [-1, -5]) {
    await clear();
    await go('/');
    await openSheet();
    await notNow();
    await dateOfIt().fill(day(offset));
    await page.getByLabel('Čas').fill('10:00');
    await button('hodně').click();
    await said('dialog').waitFor({ timeout: 3000 });
    await writeAlone();
    await noDialog();
    await said('.day').waitFor({ timeout: 3000 });
    await until(async () => assert.equal((await troubles(offset))[0]?.strength, 3));
    await go('/');
    await said('.day').waitFor({ timeout: 3000 });
    await go(`/day/${day(offset)}`);
    await said('.day').waitFor({ timeout: 3000 });
  }
  await go('/');
  await openSheet();
  await button('hodně').click();
  await said('dialog').waitFor();
  await notNow();
  await dateOfIt().fill(day(-9));
  await dateOfIt().blur();
  await until(async () => assert.equal(await said('dialog').count(), 0));
  await dialogButton('Zrušit').click();
});

await test('raised later it is new, and what was late in the evening is there after midnight', async () => {
  await clear();
  const alone = await write({ date: day(-1), time: '23:50' }, { strength: 3 });
  await go('/');
  await said('.day').waitFor({ timeout: 3000 });
  assert.equal(await page.locator('.day', { hasText: 'Potíže' }).count(), 0, 'the trouble itself is on its day');
  await api('DELETE', `/troubles/${alone.id}`);
  const weak = await write({ date: day(-2), time: '08:00' }, { strength: 1 });
  await go('/');
  await until(async () => assert.equal(await said().count(), 0));
  await go(`/day/${weak.date}`);
  await page.locator('.meal', { hasText: 'Potíže' }).click();
  await button('hodně').click();
  await said('dialog').waitFor({ timeout: 3000 });
  await dialogButton('Uložit').click();
  await noDialog();
  await go('/');
  await said('.day').waitFor({ timeout: 3000 });
  // Deleted without a signal: it is gone at once.
  await go(`/day/${weak.date}`);
  await said('.day').waitFor();
  network.down = true;
  await page.locator('.meal', { hasText: 'Potíže' }).click();
  await dialogButton('Smazat').click();
  await noDialog();
  await page.evaluate(() => { location.hash = '#/'; });
  await page.locator('.left').waitFor();
  assert.equal(await said().count(), 0);
  network.down = false;
  await until(async () => assert.equal((await troubles(-2)).length, 0), 40_000);
});

await test('a day after it was written it is only a record', async () => {
  await clear();
  const { date, time } = ago(20);
  await write({ date, time }, { strength: 3 });
  for (const [hours, count] of [[0, 1], [23, 1], [25, 0]]) {
    await onAnotherPhone({}, async (other) => {
      await go(`/day/${date}`, other);
      await other.locator('.meal', { hasText: 'Potíže' }).waitFor();
      assert.equal(await other.locator('.calling').count(), count, `after ${hours} hours`);
      // Who opens it to look at it is not told again, who taps is.
      await other.locator('.meal', { hasText: 'Potíže' }).click();
      assert.equal(await other.locator('dialog .calling').count(), count);
      await button('dost', { exact: true }, other).click();
      await button('hodně', { exact: true }, other).click();
      await other.locator('dialog .calling').waitFor({ timeout: 3000 });
      await dialogButton('Zrušit', other).click();
    }, (other) => other.clock.install({ time: Date.now() + hours * 3_600_000 }));
  }
});

await test('after midnight without a signal the evening before is still known', async () => {
  await clear();
  const tonight = new Date();
  tonight.setHours(23, 50, 0, 0);
  await onAnotherPhone({}, async (other) => {
    await write({ date: day(), time: '00:01' }, { strength: 3 });
    await go('/', other);
    await other.locator('.day .calling').waitFor();
    // It was read, and then the page starts on the next day.
    network.down = true;
    await other.clock.setSystemTime(tonight.getTime() + 20 * 60_000);
    await other.evaluate(() => { location.hash = '#/overview'; });
    await other.locator('.overview').waitFor();
    await other.evaluate(() => { location.hash = '#/'; });
    await other.locator('.day .calling').waitFor({ timeout: 3000 });
    assert.equal(await other.locator('.day', { hasText: 'Potíže' }).count(), 0, 'it is the next day');
    network.down = false;
  }, (other) => other.clock.install({ time: Date.now() }));
});

await test('when nobody knows when it was written, its own time decides', async () => {
  for (const [offset, count] of [[-2, 1], [-4, 0]]) {
    await clear();
    const entry = await addEntry(offset, '12:00', 'lunch', 'Jídlo bez klíče', [item('jídlo', 300, 100, 4, 10, 2, 3)]);
    const { written } = await api('POST', `/entries/${entry.id}/trouble`, { strength: 3 });
    assert.equal(written, null);
    await go(`/entries/${entry.date}/${entry.id}`);
    await button('hodně').waitFor();
    assert.equal(await said().count(), count, `${offset}`);
    await go('/');
    await until(async () => assert.equal(await said().count(), count));
  }
  await clear();
});

await test('large text on a small phone: whole words, and the button can be reached', async () => {
  await clear();
  await api('POST', `/entries/${meal.id}/trouble`, { key: newKey(), strength: 3 });
  const enlarge = (other) => other.route('**/css/app.css', async (route) => {
    const file = await route.fetch();
    route.fulfill({ response: file, body: (await file.text()).replace('font-size: 106.25%', 'font-size: 210%').replace('font: -apple-system-body;', '') });
  });
  for (const viewport of [{ width: 402, height: 874 }, { width: 320, height: 568 }]) {
    await onAnotherPhone({ viewport }, async (other) => {
      await button('Jinak', {}, other).click();
      await button('Potíže', { exact: true }, other).click();
      await button('hodně', { exact: true }, other).click();
      await other.locator('dialog .calling').waitFor();
      assert.ok(await other.evaluate(() => [...document.querySelectorAll('dialog *')].every((one) => one.getBoundingClientRect().right <= innerWidth + 1)));
      const first = other.locator('dialog .calling a').first();
      assert.ok(await isOver(first, dialogButton('Zapsat', other)), 'the number to call is not under the button');
      if (SHOTS) await other.screenshot({ path: `${SHOTS}/list-velky-${viewport.width}.png` });
      await dialogButton('Zapsat', other).scrollIntoViewIfNeeded();
      assert.ok(await isSeen(dialogButton('Zapsat', other)));
      await dialogButton('Zrušit', other).click();
      // At a meal the box is the narrowest.
      await go(`/entries/${day()}/${meal.id}`, other);
      await other.locator('.upset .calling').waitFor();
      const outside = await other.locator('.calling').evaluate((box) => [...box.querySelectorAll('*')]
        .filter((one) => one.getBoundingClientRect().right > box.getBoundingClientRect().right || one.scrollWidth > one.clientWidth + 1 && one.clientWidth > 0).map((one) => one.textContent));
      assert.deepEqual(outside, [], `${viewport.width}`);
    }, enlarge);
  }
});

await end();
