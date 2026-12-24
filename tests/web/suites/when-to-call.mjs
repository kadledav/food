// The sentence that says when not to wait: at every strong trouble, at once,
// also without a signal, and never in the way.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, troubles, addEntry, startOver, go, button, dialogButton, settled, noDialog, onAnotherPhone } = await start();
const SHOTS = process.env.FOOD_SHOTS;
const shot = async (name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
const said = (where = '') => page.locator(`${where} .calling`);
const words = async (where) => (await said(where).innerText()).replace(/\u00a0/g, ' ').replace(/\s+/g, ' ');
const RIGHT = 'Nečekej a volej 155 nebo 112 Stačí jedno z toho: náhlá prudká bolest bolest do zad se zvracením horečka nebo zimnice žloutne ti kůže nebo oči '
  + 'Hned k lékaři nebo na pohotovost Stačí jedno z toho: bolest déle než půl hodiny zvracíš a neudržíš ani vodu tmavá moč a světlá stolice';
/** Is it whole on the screen? */
const isSeen = (locator) => locator.evaluate((element) => {
  const { top, bottom } = element.getBoundingClientRect();
  return top >= 0 && bottom <= innerHeight;
});

/** Hours ago as the server takes it. */
const ago = (hours) => {
  const then = new Date(Date.now() - hours * 3_600_000);
  return { date: then.toLocaleDateString('sv'), time: then.toTimeString().slice(0, 5) };
};

await startOver();
/** No troubles of the last days. */
const clear = async () => {
  for (const offset of [0, -1, -2]) {
    const { entries, troubles: alone } = await api('GET', `/days/${day(offset)}`);
    for (const { id } of alone) await api('DELETE', `/troubles/${id}`);
    for (const { trouble } of entries) if (trouble) await api('DELETE', `/troubles/${trouble.id}`);
  }
};
const meal = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [item('kuře', 150, 200, 40, 0, 3, 6)]);

await test('at a meal it comes with the strongest one and without a signal', async () => {
  await go(`/zaznam/${day()}/${meal.id}`);
  network.down = true;
  await button('Nesedlo mi to').click();
  await button('dost').click();
  await until(async () => assert.equal(await button('dost').getAttribute('aria-pressed'), 'true'));
  assert.equal(await said().count(), 0);
  await button('hodně').click();
  await said('.upset').waitFor();
  assert.equal(await words('.upset'), RIGHT);
  assert.equal(await page.locator('dialog').count(), 0, 'no window');
  assert.equal((await page.locator('#announced').textContent()).replace(/[\u00a0]/g, ' ').replace(/[.,]/g, ''), RIGHT, 'the same is said aloud');
  assert.deepEqual(await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getAttribute('href'))), ['tel:155', 'tel:112']);
  for (const { width, height } of await page.locator('.calling a').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().toJSON()))) {
    assert.ok(width >= 44 && height >= 44, `${width} x ${height}`);
  }
  await said().scrollIntoViewIfNeeded();
  await shot('jidlo');
  network.down = false;
  await until(async () => assert.equal((await api('GET', `/entries/${meal.id}`)).trouble?.strength, 3), 40_000);
});

await test('without a meal it does not hold up the writing', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Potíže').click();
  await button('hodně').click();
  await said('dialog').waitFor();
  assert.equal(await words('dialog'), RIGHT);
  await settled();
  await shot('list');
  assert.ok(await isSeen(dialogButton('Zapsat')), 'the button to write it down is on the screen');
  await button('trochu').click();
  assert.equal(await said('dialog').count(), 0);
  await button('hodně').click();
  await dialogButton('Zapsat').click();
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
  await button('Jinak').click();
  await button('Potíže').click();
  await button('hodně').click();
  await dialogButton('Zapsat').click();
  await noDialog();
  await said('.day').waitFor({ timeout: 3000 });
  assert.equal(await words('.day'), RIGHT);
  const row = page.locator('.queued', { hasText: 'Potíže' });
  await row.waitFor();
  assert.match(await row.innerText(), /hodně/);
  await shot('den-bez-signalu');
  // Also after the app was closed.
  await page.evaluate(() => { location.hash = '#/prehled'; });
  await page.locator('.overview').waitFor();
  await page.evaluate(() => { location.hash = '#/'; });
  await said('.day').waitFor();
  network.down = false;
  await until(async () => assert.equal((await troubles())[0]?.strength, 3), 40_000);
  await until(async () => assert.equal(await page.locator('.queued').count(), 0));
  assert.equal(await words('.day'), RIGHT);
});

await test('at a marked meal it is on the day too, for a day', async () => {
  await clear();
  const mark = (entry, about) => api('POST', `/entries/${entry.id}/trouble`, { key: newKey(), ...about });
  await mark(meal, { strength: 2 });
  await go('/');
  await page.locator('.day', { hasText: 'Nesedlo mi to' }).waitFor();
  assert.equal(await said().count(), 0);
  await clear();
  await mark(meal, { strength: 3 });
  await go('/');
  await said('.day').waitFor();
  assert.equal(await words('.day'), RIGHT);

  const old = await addEntry(-300, '12:00', 'lunch', 'Dávná polévka', [item('polévka', 300, 100, 4, 10, 2, 3)]);
  await mark(old, { strength: 3 });
  await go(`/zaznam/${old.date}/${old.id}`);
  await button('hodně').waitFor();
  assert.equal(await said().count(), 0, 'a record of the last year');
  await go(`/den/${old.date}`);
  await page.locator('.meal', { hasText: 'Dávná polévka' }).waitFor();
  assert.equal(await said().count(), 0);

  // It came a day later than the meal was eaten.
  const { date, time } = ago(30);
  const later = await api('POST', '/entries', { key: newKey(), date, time, meal: 'dinner', title: 'Večeře', items: [item('večeře', 300, 100, 4, 10, 2, 3)], flags: [] });
  await mark(later, { strength: 3, hours: 12 });
  await go(`/zaznam/${date}/${later.id}`);
  await said('.upset').waitFor();
});

await test('a trouble is recent for a whole day and no longer', async () => {
  for (const [hours, count] of [[22, 1], [26, 0]]) {
    await clear();
    const { date, time } = ago(hours);
    await api('POST', '/troubles', { key: newKey(), date, time, strength: 3 });
    await go(`/den/${date}`);
    await page.locator('.meal', { hasText: 'Potíže' }).waitFor();
    assert.equal(await said().count(), count, `${hours} hours ago`);
  }
  await clear();
  // The sheet follows the time that is written in it.
  await go('/');
  await button('Jinak').click();
  await button('Potíže').click();
  await button('hodně').click();
  await said('dialog').waitFor();
  await page.getByLabel('Kdy').fill(day(-6));
  await page.getByLabel('Kdy').blur();
  await until(async () => assert.equal(await said('dialog').count(), 0));
  await page.getByLabel('Kdy').fill(day());
  await page.getByLabel('Kdy').blur();
  await said('dialog').waitFor();
  await dialogButton('Zavřít').click();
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
      await other.locator('dialog .calling').scrollIntoViewIfNeeded();
      if (SHOTS) await other.screenshot({ path: `${SHOTS}/list-velky-${viewport.width}.png` });
      await dialogButton('Zapsat', other).scrollIntoViewIfNeeded();
      assert.ok(await isSeen(dialogButton('Zapsat', other)));
      await dialogButton('Zavřít', other).click();
      // At a meal the box is the narrowest.
      await go(`/zaznam/${day()}/${meal.id}`, other);
      await other.locator('.upset .calling').waitFor();
      const outside = await other.locator('.calling').evaluate((box) => [...box.querySelectorAll('*')]
        .filter((one) => one.getBoundingClientRect().right > box.getBoundingClientRect().right || one.scrollWidth > one.clientWidth + 1 && one.clientWidth > 0).map((one) => one.textContent));
      assert.deepEqual(outside, [], `${viewport.width}`);
    }, enlarge);
  }
});

await test('a day of last week is only a record', async () => {
  await api('POST', '/troubles', { key: newKey(), date: day(-6), time: '15:00', strength: 3 });
  await go(`/den/${day(-6)}`);
  await page.locator('.meal', { hasText: 'Potíže' }).waitFor();
  assert.equal(await said().count(), 0);
});

await end();
