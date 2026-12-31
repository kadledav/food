// A meal put together by hand: too much fat is said before it is saved, and
// what is counted in pieces can be written in pieces.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const {
  page, network, test, end, addEntry, changeProfile, entries, fresh, go, goAnew, leaveBy, settled, button, dialogButton, text, reads, startOver, online, setHidden, addPhotoEntry, analysed,
} = await start({ beforeEach: 'startOver', analysisDelay: 4 });

const warning = page.locator('.over-limit');
const today = day();
const short = page.locator('.over-short');
const said = async () => (await warning.innerText()).replace(/\u00a0/g, ' ').trim();
const says = (wanted) => until(async () => (typeof wanted === 'string' ? assert.equal(await said(), wanted) : assert.match(await said(), wanted)));
const announced = async () => ((await page.locator('#announced').textContent()) ?? '').replace(/\u00a0/g, ' ');
const grams = (row = 0) => page.locator('.item-grams input').nth(row);
const pieces = (row = 0) => page.locator('.item-edit').nth(row).getByLabel(/^Kusy/);

/** Something of which 100 g have this much fat, put into the open form. */
const addByHand = async (name, fat, weight = '100') => {
  if (!await page.locator('#add-search').isVisible()) await button('Přidat položku').click();
  await page.locator('#add-search').fill(name);
  const before = await page.locator('.item-edit').count();
  await dialogButton('Nová položka').click();
  const row = page.locator('.item-edit').nth(before);
  await row.getByLabel('Energie (kcal)').fill('300');
  await row.getByLabel('Tuky (g)').fill(String(fat));
  await row.getByLabel('Gramy').fill(weight);
};
const fromBasic = async (name) => {
  if (!await page.locator('#add-search').isVisible()) await button('Přidat položku').click();
  await page.locator('#add-search').fill(name);
  await page.locator('.offer').first().click();
  await settled();
};
/** The reason in the diary, in whole grams as it is shown there. */
const reasonIn = async (id, date = day()) => {
  await go(`/entries/${date}/${id}`);
  return text('.entry .verdict');
};

await test('over the limit of a meal: said while it is typed, the same as in the diary then', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Klobása', 14);
  await settled();
  assert.equal(await said(), '', 'nothing is said about what is under the limit');
  const place = await grams().boundingBox();
  const save = await button('Uložit').boundingBox();
  await grams().fill('200');
  await says('28 g tuku, limit na jídlo je 15 g.');
  assert.deepEqual(await grams().boundingBox(), place, 'the field stays under the finger');
  assert.deepEqual(await button('Uložit').boundingBox(), save);
  const high = (await warning.boundingBox()).height;
  await grams().fill('20');
  await says('');
  assert.ok(Math.abs((await warning.boundingBox()).height - high) < 0.1, 'what is below stays where it is');
  await grams().fill('200');
  await says(/^28 g/);
  await leaveBy(button('Uložit'));
  const [entry] = await entries();
  assert.match(await reasonIn(entry.id), /28 g tuku, limit na jídlo je 15 g/);
});

await test('it is seen by the button also over the keyboard, and the field is not behind it', async () => {
  for (const [width, height, keyboard, size] of [[402, 874, 336, 100], [320, 568, 253, 100], [320, 568, 253, 200], [375, 667, 260, 180]]) {
    await page.setViewportSize({ width, height });
    await goAnew(`/new-entry/${day()}`);
    await page.evaluate((percent) => { document.documentElement.style.fontSize = `${percent}%`; }, size);
    await addByHand('Klobása', 14);
    await settled();
    assert.equal(await short.isVisible(), false);
    await grams().tap();
    await page.evaluate(async (covered) => {
      Object.defineProperty(visualViewport, 'height', { configurable: true, get: () => innerHeight - covered });
      visualViewport.dispatchEvent(new Event('resize'));
      await new Promise((resolve) => { setTimeout(resolve, 400); });
    }, keyboard);
    const save = await button('Uložit').boundingBox();
    await grams().fill('200');
    await short.waitFor();
    assert.match(await short.innerText(), /^\s*Tuk je nad\slimitem\s*$/);
    await settled();
    assert.deepEqual(await button('Uložit').boundingBox(), save, 'the button does not move');
    const [field, bar] = [await grams().boundingBox(), await page.locator('.form-bar').boundingBox()];
    assert.ok(field.y >= 0 && field.y + field.height <= bar.y, `${width} px, ${size} %: the field is behind the bar`);
    assert.ok(bar.y + bar.height <= height - keyboard + 1);
    await startOver();
  }
  await page.setViewportSize({ width: 402, height: 874 });
});

await test('with what was already at that meal and on that day', async () => {
  await addEntry(0, '12:01', 'lunch', 'Polévka', [item('polévka', 300, 200, 5, 18, 8, 10)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Řízek', 9);
  await says('S tím, co už bylo k obědu, až 19 g tuku, limit na jídlo je 15 g.');
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 38, 38)]);
  await page.goto('about:blank');
  await go(`/new-entry/${day()}`);
  await says('S tím, co už bylo k obědu, až 19 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 57 g tuku, limit na den je 50 g.');
  await leaveBy(button('Uložit'));
  const written = (await entries()).find(({ title }) => title === 'Řízek');
  assert.match((await reasonIn(written.id)), /S tím, co už bylo k obědu, až 19 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 57 g tuku, limit na den je 50 g\./);
});

await test('it never says that it fits, and an apple is not blamed for the rest', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 60, 60)]);
  await goAnew(`/new-entry/${day()}`);
  await fromBasic('jablko');
  assert.equal(await said(), '');
  await addByHand('Sýr', 5);
  await says('S tím, co už ten den bylo, je to 65 g tuku, limit na den je 50 g.');
  assert.doesNotMatch(await text(), /vejde|v pohodě/i);
});

await test('another day is judged by itself, also when it is chosen in the form', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 48, 48)]);
  await addEntry(-1, '12:00', 'lunch', 'Salát', [item('salát', 100, 100, 5, 0, 1, 1)]);
  await addEntry(-2, '08:00', 'breakfast', 'Koláč', [item('koláč', 100, 600, 5, 0, 45, 45)]);
  await goAnew(`/new-entry/${day(-1)}`);
  await addByHand('Sýr', 10);
  await settled();
  assert.equal(await said(), '');
  await page.getByLabel('Den').fill(day(-2));
  await says('S tím, co už ten den bylo, je to 55 g tuku, limit na den je 50 g.');
  await page.getByLabel('Den').fill(day(-1));
  await says('');
  await page.getByLabel('Den').fill(day());
  await says(/je to 58 g tuku/);
});

await test('a meal that is changed is not counted twice, and its own day counts', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 48, 48)]);
  await addEntry(-1, '08:00', 'breakfast', 'Kaše', [item('kaše', 100, 600, 5, 0, 30, 30)]);
  const { id } = await addEntry(-1, '12:00', 'lunch', 'Kuře', [item('kuře', 100, 300, 5, 0, 14, 14)]);
  await goAnew(`/entries/${day(-1)}/${id}/edit`);
  assert.equal(await said(), '');
  await grams().fill('107');
  await settled();
  assert.equal(await said(), '', '15.0 g is not over');
  await grams().fill('150');
  await says('21 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 51 g tuku, limit na den je 50 g.');
  await leaveBy(button('Uložit'));
  await reads(/21 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 51 g/, '.entry .verdict');
});

await test('unknown or without the diet: nothing is said', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Klobása', 28);
  await says(/^28 g/);
  // More of it can only be worse.
  await button('Přidat položku').click();
  await dialogButton('Nová položka').click();
  await says('28 g tuku, limit na jídlo je 15 g. Hodnoty nejsou úplné, tuku může být víc.');
  await page.getByRole('button', { name: /^Odebrat/ }).first().click();
  await says('');
  await changeProfile({ diet: { enabled: false } });
  await startOver();
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Klobása', 40);
  await settled();
  assert.equal(await said(), '');
  await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
});

await test('a screen reader hears it once after typing, not at every key', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Klobása', 14);
  await page.evaluate(() => {
    window.heard = [];
    new MutationObserver(() => window.heard.push(document.getElementById('announced').textContent)).observe(document.getElementById('announced'), { childList: true, characterData: true, subtree: true });
  });
  await grams().fill('');
  await grams().pressSequentially('2222', { delay: 60 });
  await until(async () => assert.match(await announced(), /limit na jídlo je 15 g/));
  assert.equal((await page.evaluate(() => window.heard)).length, 1);
  assert.equal(await warning.getAttribute('role'), null);
});

await test('on a weak signal the form does not wait for the day, and its late answer moves nothing', async () => {
  await addEntry(0, '12:01', 'lunch', 'Polévka', [item('polévka', 300, 200, 5, 18, 8, 10)]);
  await page.goto('about:blank');
  const asked = network.rule('GET', /\/api\/days\//, 'slow', 9, 4000);
  await page.goto(`${network.url}/#/new-entry/${today}`);
  await page.locator('#add-search').waitFor({ timeout: 2500 });
  await addByHand('Klobása', 16);
  // Sure whatever the day has.
  await says('16 g tuku, limit na jídlo je 15 g.');
  await grams().blur();
  const places = () => page.locator('.editor').evaluate((form) => [...form.querySelectorAll('input, button, .chip, label')].map((one) => {
    const { x, y } = one.getBoundingClientRect();
    return `${one.textContent.trim() || one.id} ${Math.round(x)} ${Math.round(y)}`;
  }));
  // The bar tells its height to the page only in the next frame.
  const drawn = () => page.evaluate(() => new Promise((resolve) => { requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(resolve, 50))); }));
  await drawn();
  await page.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
  const before = await places();
  // Not by `fill`, which would scroll to the field.
  await grams().evaluate((input) => {
    input.value = '90';
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  await says('');
  await drawn();
  assert.deepEqual(await places(), before, 'at the end of the page nothing moves when the warning goes');
  assert.equal(await said(), '', 'the day is not known yet');
  await says('S tím, co už bylo k obědu, až 24 g tuku, limit na jídlo je 15 g.');
  assert.ok(asked.hits > 0);
  await drawn();
  assert.deepEqual(await places(), before);
  network.clear();
  await leaveBy(button('Uložit'));
  assert.equal((await entries()).length, 2);
});

await test('with large text the short warning stays by the button and has its name', async () => {
  for (const [width, height, size] of [[375, 667, 180], [375, 667, 200], [320, 568, 160], [320, 568, 200], [402, 874, 210]]) {
    await page.setViewportSize({ width, height });
    await goAnew(`/new-entry/${day()}`);
    await page.evaluate((percent) => { document.documentElement.style.fontSize = `${percent}%`; }, size);
    await addByHand('Klobása', 14);
    await settled();
    const save = await button('Uložit').boundingBox();
    await grams().fill('200');
    await says(/^28 g/);
    await settled();
    const at = `${width} px, ${size} %`;
    assert.deepEqual(await button('Uložit').boundingBox(), save, `${at}: the button does not move`);
    assert.ok(await short.locator('.icon').isVisible(), at);
    const box = await short.locator('.verdict').boundingBox();
    assert.ok(box.x >= 0 && box.x + box.width <= width && box.y + box.height <= height, at);
    assert.match(await page.locator('.form-bar').ariaSnapshot(), /Tuk je nad\slimitem/, at);
    assert.ok((await page.locator('.form-bar').boundingBox()).height <= height * 0.42, at);
    await startOver();
  }
  await page.setViewportSize({ width: 402, height: 874 });
});

await test('without a signal from the start it goes by what the phone knows', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 45, 45)]);
  await fresh();
  network.down = true;
  // Older than what is sure.
  await page.evaluate(() => { const real = Date.now; Date.now = () => real() + 60_000; });
  await page.evaluate((hash) => { location.hash = hash; }, `#/new-entry/${day()}`);
  await page.locator('#add-search').waitFor();
  await addByHand('Sýr', 10);
  await says(/je to 55 g tuku, limit na den je 50 g\.$/);
  network.clear();
});

await test('without a signal it goes by what the phone knows', async () => {
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 45, 45)]);
  await fresh();
  await go(`/new-entry/${day()}`);
  network.down = true;
  await addByHand('Sýr', 10);
  await says(/je to 55 g tuku, limit na den je 50 g\.$/);
  await button('Uložit', { exact: true }).click();
  await page.locator('.error').filter({ hasText: /\S/ }).waitFor();
  await grams().fill('110');
  await says(/je to 56 g tuku, limit na den je 50 g\.$/);
  network.down = false;
});

await test('a meal whose answer got lost is not counted twice', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', 14);
  network.rule('POST', /^\/api\/entries$/, 'lose', 9);
  await button('Uložit', { exact: true }).click();
  await page.locator('.error').filter({ hasText: /\S/ }).waitFor();
  await page.goto('about:blank');
  await go(`/new-entry/${day()}`);
  await grams().waitFor();
  await settled();
  assert.equal((await entries()).length, 1);
  assert.equal(await said(), '');
  await grams().fill('200');
  await says('28 g tuku, limit na jídlo je 15 g.');
  network.clear();
});

await test('after a save without a signal every day is still judged, only this very meal is left out', async () => {
  await addEntry(-1, '08:00', 'breakfast', 'Koláč', [item('koláč', 100, 600, 5, 0, 45, 45)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', 10);
  await button('Změnit čas').click();
  await page.getByLabel('Den').fill(day(-1));
  await says(/je to 55 g tuku/);
  await page.getByLabel('Den').fill(day());
  await says('');
  network.down = true;
  await button('Uložit', { exact: true }).click();
  await page.locator('.error').filter({ hasText: /\S/ }).waitFor();
  network.down = false;
  await page.getByLabel('Den').fill(day(-1));
  await says(/je to 55 g tuku/);
  // What another phone writes meanwhile is no reason to be silent either.
  await page.getByLabel('Den').fill(day());
  await addEntry(0, '07:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 47, 47)]);
  await online();
  await says(/je to 57 g tuku/);
});

await test('a save to a day that the phone does not know leaves no other meal out', async () => {
  await addEntry(-3, '12:30', 'lunch', 'Sýr', [item('sýr', 100, 300, 5, 0, 14, 14)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', 14);
  await settled();
  network.down = true;
  await button('Změnit čas').click();
  await page.getByLabel('Den').fill(day(-3));
  await page.getByLabel('Čas').fill('12:30');
  await button('Uložit', { exact: true }).click();
  await page.locator('.error').filter({ hasText: /\S/ }).waitFor();
  network.down = false;
  await online();
  await says('S tím, co už bylo k obědu, 28 g tuku, limit na jídlo je 15 g.');
});

await test('limits changed on another phone hold in the open form', async () => {
  const backToApp = async () => {
    await setHidden(true);
    await setHidden(false);
  };
  const diet = (enabled, meal) => changeProfile({ diet: { enabled, limits: { meal, day: 50 } } });
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', 14);
  await settled();
  assert.equal(await said(), '');
  try {
    await diet(true, 10);
    await backToApp();
    await says('14 g tuku, limit na jídlo je 10 g.');
    await diet(false, 10);
    await backToApp();
    await says('');
    // The same when the phone has not known about the diet at all.
    await startOver();
    await goAnew(`/new-entry/${day()}`);
    await addByHand('Sýr', 40);
    await settled();
    assert.equal(await said(), '');
    await diet(true, 12);
    await backToApp();
    await says('40 g tuku, limit na jídlo je 12 g.');
  } finally {
    await diet(true, 15);
  }
});

await test('what comes to the day while the form is open counts too', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', 10);
  await settled();
  assert.equal(await said(), '');
  await addEntry(0, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 48, 48)]);
  await online();
  await says(/je to 58 g tuku, limit na den je 50 g\.$/);
});

await test('an estimate that ends while the form is open counts by itself', async () => {
  const { id } = await addPhotoEntry({ note: 'polévka', time: '12:01', meal: 'lunch' });
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', '14,9');
  assert.equal(await said(), '');
  const { totals } = await analysed(id);
  assert.ok(totals.fat_high > 0.1);
  await says(/^S tím, co už bylo k obědu, .*limit na jídlo je 15 g/);
});

await test('each food is rounded before the sum, and what makes no sense takes nothing away', async () => {
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Sýr', '7,55');
  await addByHand('Šunka', '7,47');
  await says('16 g tuku, limit na jídlo je 15 g.');
  await addByHand('Tvaroh', '-9');
  await says('16 g tuku, limit na jídlo je 15 g. Hodnoty nejsou úplné, tuku může být víc.');
});

await test('two late snacks, after midnight and before the next one, are two meals', async () => {
  await addEntry(0, '00:20', 'late_snack', 'Sýr', [item('sýr', 100, 300, 5, 0, 10, 10)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Šunka', 9);
  await button('Změnit čas').click();
  await page.getByLabel('Čas').fill('22:00');
  await settled();
  assert.equal(await said(), '');
  await page.getByLabel('Čas').fill('01:00');
  await says('S tím, co už bylo k pozdní svačině, 19 g tuku, limit na jídlo je 15 g.');
});

await test('what is not to blame for a meal over the limit is not blamed, in the words of the diary', async () => {
  await addEntry(0, '12:01', 'lunch', 'Řízek', [item('řízek', 200, 600, 30, 20, 23, 23)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Salát', 2);
  await says('Nejisté. Zkontroluj, jestli to není smažené nebo ostré. Oběd už předtím byl přes limit: 23 z 15 g.');
  assert.equal(await short.isVisible(), false);
  await button('nic z toho').click();
  await says('Samo v pohodě, 2 g tuku. Oběd ale už předtím byl přes limit: 23 z 15 g.');
  const words = await said();
  await grams().fill('1000');
  await says('20 g tuku, limit na jídlo je 15 g.');
  await short.waitFor();
  await grams().fill('100');
  await says(words);
  assert.equal(await short.isVisible(), false);
  await leaveBy(button('Uložit'));
  const { id } = (await entries()).find(({ title }) => title === 'Salát');
  assert.equal((await reasonIn(id)).replace(/\u00a0/g, ' ').trim(), words);
});

await test('what was eaten later takes no blame off what is written before it', async () => {
  await addEntry(0, '11:30', 'lunch', 'Polévka', [item('polévka', 300, 200, 5, 18, 10)]);
  await addEntry(0, '12:15', 'lunch', 'Řízek', [item('řízek', 200, 600, 30, 20, 20)]);
  await goAnew(`/new-entry/${day()}`);
  await addByHand('Knedlík', 8);
  await button('nic z toho').click();
  await button('Změnit čas').click();
  await page.getByLabel('Čas').fill('11:50');
  await says('S tím, co už bylo k obědu, 38 g tuku, limit na jídlo je 15 g.');
  await short.waitFor();
  // At the same minute it comes after what is written already, and that is to blame.
  await page.getByLabel('Čas').fill('12:15');
  await says('Samo v pohodě, 8 g tuku. Oběd ale už předtím byl přes limit: 30 z 15 g.');
  await page.getByLabel('Čas').fill('11:50');
  await short.waitFor();
  await leaveBy(button('Uložit'));
  const { id } = (await entries()).find(({ title }) => title === 'Knedlík');
  assert.match(await reasonIn(id), /S tím, co už bylo k obědu, 18 g tuku, limit na jídlo je 15 g/);
  await goAnew(`/entries/${day()}/${id}/edit`);
  await says(/^S tím, co už bylo k obědu, 38 g/);
  await short.waitFor();
});

await test('two courses that are over the limit only together do not excuse the one between them', async () => {
  await addEntry(-1, '12:00', 'lunch', 'Polévka', [item('polévka', 300, 200, 5, 18, 10)]);
  await addEntry(-1, '12:45', 'lunch', 'Koláč', [item('koláč', 100, 300, 5, 30, 8)]);
  await goAnew(`/new-entry/${day(-1)}`);
  await addByHand('Knedlík', 7);
  await button('nic z toho').click();
  await page.getByLabel('Čas').fill('12:20');
  await says('S tím, co už bylo k obědu, 25 g tuku, limit na jídlo je 15 g.');
  await short.waitFor();
});

await test('a meal over its limit before does not excuse what takes the day over', async () => {
  await addEntry(-1, '08:00', 'breakfast', 'Slanina', [item('slanina', 100, 600, 5, 0, 28)]);
  await addEntry(-1, '12:00', 'lunch', 'Řízek', [item('řízek', 200, 600, 30, 20, 18)]);
  const { id } = await addEntry(-1, '12:30', 'lunch', 'Salát', [item('salát', 100, 100, 1, 1, 1)]);
  await addEntry(-1, '19:00', 'dinner', 'Chléb', [item('chléb', 100, 250, 5, 40, 5)]);
  await goAnew(`/entries/${day(-1)}/${id}/edit`);
  await grams().fill('500');
  await says('S tím, co už bylo k obědu, 23 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 56 g tuku, limit na den je 50 g.');
  await short.waitFor();
  await leaveBy(button('Uložit'));
  await reads(/23 g tuku, limit na jídlo je 15 g; s tím, co už ten den bylo, je to 51 g/, '.entry .verdict');
});

await test('without a signal the limits are those that the phone was told last', async () => {
  try {
    await startOver();
    await goAnew('/');
    await settled();
    await changeProfile({ diet: { enabled: true, limits: { meal: 5, day: 20 } } });
    await online();
    await reads(/Tuky \| 0 \/ 20 g/);
    network.down = true;
    await page.evaluate((hash) => { location.hash = hash; }, `#/new-entry/${day()}`);
    await page.locator('#add-search').waitFor();
    await addByHand('Sýr', 10);
    await says('10 g tuku, limit na jídlo je 5 g.');
  } finally {
    network.down = false;
    await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
  }
});

await test('after a start without a signal the stricter of the remembered limits hold', async () => {
  const diet = (meal, most, enabled = true) => ({ diet: { enabled, limits: { meal, day: most } } });
  const here = (change) => page.evaluate(async (changes) => { await (await import('/js/person.js')).changePerson(changes); }, change);
  const elsewhere = async (change) => {
    await changeProfile(change);
    await online();
    await settled();
  };
  try {
    for (const [first, change, next, fat, words] of [
      // The profile is the newer one, or the day is, or nobody can tell which.
      [diet(15, 50), here, diet(5, 50), 9, '9 g tuku, limit na jídlo je 5 g.'],
      [diet(15, 50), elsewhere, diet(5, 50), 9, '9 g tuku, limit na jídlo je 5 g.'],
      [diet(5, 50), here, diet(8, 8), 9, '9 g tuku, limit na jídlo je 5 g; 9 g tuku, limit na den je 8 g.'],
      [diet(15, 50), here, diet(15, 50, false), 20, '20 g tuku, limit na jídlo je 15 g.'],
      [diet(15, 50), elsewhere, diet(15, 50, false), 20, '20 g tuku, limit na jídlo je 15 g.'],
    ]) {
      await startOver();
      await changeProfile(first);
      await fresh();
      await change(next);
      await page.goto('about:blank');
      network.down = true;
      await page.goto(`${network.url}/#/new-entry/${today}`);
      await page.locator('#add-search').waitFor();
      await addByHand('Sýr', fat);
      await says(words);
      // What the server says then holds, also when it is milder.
      network.down = false;
      await online();
      const { enabled, limits } = next.diet;
      await says(!enabled || fat <= Math.min(limits.meal, limits.day) ? '' : /limit na/);
    }
  } finally {
    network.down = false;
    await changeProfile(diet(15, 50));
  }
});

await test('the phone and the server have the same rule and the same words', async () => {
  // Always the same days: a small generator of numbers.
  let seed = 7;
  const below = (count) => { seed = (seed * 48271) % 2147483647; return seed % count; };
  const kinds = ['breakfast', 'morning_snack', 'lunch', 'afternoon_snack', 'dinner', 'late_snack'];
  const days = [];
  for (let back = 1; back <= 120; back += 1) {
    const [one, other] = [kinds[below(6)], kinds[below(6)]];
    // In any order and also at the same minute: the diary goes by the time and then by the number.
    const times = Array.from({ length: 1 + below(5) }, () => `${String(8 + below(12)).padStart(2, '0')}:${String(below(6) * 10).padStart(2, '0')}`);
    for (const time of times) {
      const meal = below(4) ? one : other;
      const parts = Array.from({ length: 1 + below(2) }, () => { const fat = below(2) ? below(1500) / 100 : below(500) / 100; return { fat, fat_high: fat + (below(2) ? 0 : below(900) / 100) }; });
      const flags = [[], null, ['fried', 'spicy']][below(3)];
      const { id } = await addEntry(-back, time, meal, 'Jídlo', parts.map(({ fat, fat_high: high }) => item('jídlo', 300, 400, 5, 5, fat, high)), flags);
      days.push({ date: day(-back), id, time, meal, parts, flags });
    }
  }
  const judged = () => page.evaluate(async (all) => {
    const [diary, { fullVerdict }, { fatLimits }, { roundedReason }, { overLimit }] = await Promise.all(['diary', 'verdict', 'person', 'format', 'views/over-limit'].map((name) => import(`/js/${name}.js`)));
    const plain = (words) => words.replaceAll('\u00a0', ' ');
    const result = [];
    for (const { date, id, time, meal, parts, flags } of all) {
      const known = await diary.loadDay(date, date);
      const entry = known.entries.find((one) => one.id === id);
      const { verdict } = entry;
      const leaving = new AbortController();
      const over = overLimit({ moment: () => ({ date, time, meal }), isOwn: (one) => one.id === id, signal: leaving.signal });
      over.judge(parts, false, flags);
      leaving.abort();
      const [said] = over.element.children;
      // All of what the diary says, but for flags and what is only near a limit.
      const reasons = verdict.reason.slice(0, -1).split('; ').filter((reason) => reason.includes(', limit na ')).join('; ');
      const server = verdict.alone ? `${verdict.alone.level}, not blamed: ${plain(fullVerdict(entry, fatLimits()).textContent)}`
        : reasons && `${verdict.level}, blamed: ${plain(roundedReason(`${reasons[0].toUpperCase()}${reasons.slice(1)}.`))}`;
      const level = said && ['ok', 'careful', 'avoid'].find((one) => said.classList.contains(one) || (one === 'careful' && said.classList.contains('asking')));
      const phone = said ? `${level}, ${over.short.hidden ? 'not blamed' : 'blamed'}: ${plain(said.textContent)}` : '';
      result.push({ server, phone, isLast: known.entries.at(-1).id === id, at: `${date} ${time}` });
    }
    return result;
  }, days);
  const isBlamed = (words) => /^\w+, blamed: /.test(words);
  const compared = [];
  try {
    for (const limits of [{ meal: 7.5, day: 20 }, { meal: 15, day: 50 }]) {
      await changeProfile({ diet: { enabled: true, limits } });
      await fresh();
      const all = await judged();
      const last = all.filter(({ isLast }) => isLast);
      assert.deepEqual(last.map(({ phone }) => phone), last.map(({ server }) => server));
      // Of what stands earlier in the day the form may warn more, because of what was eaten later, but never less.
      const levels = ['', 'ok', 'careful', 'avoid'];
      const levelOf = (words) => levels.indexOf(words.split(',')[0]);
      assert.deepEqual(all.filter(({ server, phone }) => phone !== server && !(isBlamed(phone) && levelOf(phone) >= levelOf(server))), []);
      compared.push(...all);
    }
  } finally {
    await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
  }
  assert.ok(compared.some(({ isLast, server, phone }) => !isLast && phone === server && /už předtím/.test(phone)));
  assert.ok(compared.some(({ isLast, server, phone }) => !isLast && phone !== server));
  for (const words of [/^$/, /^careful, blamed: .*limit na jídlo/, /^avoid, blamed: /, /S tím, co už bylo k /, /limit na den/, /^ok, not blamed: Samo v pohodě, .* ale už předtím/,
    /^careful, not blamed: Nejisté\. /, /not blamed: Nešetrné\. Smažené, ostré\. /, /not blamed: Na hraně\. .* už předtím/]) assert.ok(compared.some(({ server }) => words.test(server)), String(words));
  // Every kind of meal by its name.
  const named = await page.evaluate(async (all) => { const { forMeal } = await import('/js/verdict.js'); return all.map(forMeal); }, kinds);
  assert.deepEqual(named.map((one) => one.replace('\u00a0', ' ')), ['ke snídani', 'k dopolední svačině', 'k obědu', 'k odpolední svačině', 'k večeři', 'k pozdní svačině']);
});

await test('in pieces: nonsense is refused, not passed over', async () => {
  await goAnew(`/new-entry/${day()}`);
  await fromBasic('vejce');
  for (const wrong of ['0', '-2', 'dvě']) {
    await pieces().fill(wrong);
    await pieces().blur();
    assert.equal(await pieces().inputValue(), wrong);
    await button('Uložit', { exact: true }).click();
    await reads(/kusy zadej jako číslo větší než nula/, '.form-bar .error');
  }
  assert.equal((await entries()).length, 0);
  for (const many of ['9999', '1e3', '101']) {
    await pieces().fill(many);
    await pieces().blur();
    assert.equal(await grams().inputValue(), '50');
    await button('Uložit', { exact: true }).click();
    await reads(/kusů může být nejvýš 100/, '.form-bar .error');
  }
  await pieces().fill('2 ks');
  assert.equal(await grams().inputValue(), '100');
  await pieces().fill('0');
  // Typed grams win.
  await grams().fill('150');
  assert.equal(await pieces().inputValue(), '3');
  await pieces().fill('2 ks');
  await leaveBy(button('Uložit'));
  assert.equal((await entries())[0].items[0].grams, 100);
});

await test('in pieces: the grams follow and are what is stored', async () => {
  await goAnew(`/new-entry/${day()}`);
  await fromBasic('rohlík');
  assert.equal(await pieces().inputValue(), '1');
  assert.equal(await grams().inputValue(), '43');
  await pieces().fill('2');
  assert.equal(await grams().inputValue(), '86');
  assert.match(await text('.item-said'), /234 kcal/);
  await pieces().fill('1,5');
  assert.equal(await grams().inputValue(), '65');
  await pieces().fill('');
  assert.equal(await grams().inputValue(), '65', 'nothing typed changes nothing');
  await pieces().blur();
  assert.equal(await pieces().inputValue(), '1,5');
  // Typed grams win.
  await grams().fill('100');
  assert.equal(await pieces().inputValue(), '');
  await grams().fill('129');
  assert.equal(await pieces().inputValue(), '3');
  await pieces().fill('2');
  await leaveBy(button('Uložit'));
  const [{ id, items: [roll] }] = await entries();
  assert.deepEqual([roll.name, roll.grams, roll.kcal], ['Rohlík', 86, 234]);
  await go(`/entries/${day()}/${id}/edit`);
  assert.equal(await pieces().inputValue(), '2');
});

await test('pieces only where the usual portion is one', async () => {
  await goAnew(`/new-entry/${day()}`);
  for (const name of ['vejce', 'jablko', 'banán']) await fromBasic(name);
  assert.equal(await page.getByLabel(/^Kusy/).count(), 3);
  for (const name of ['mléko', 'rýže', 'vepřové', 'jahody']) await fromBasic(name);
  assert.equal(await page.getByLabel(/^Kusy/).count(), 3);
  // Under another name it is other food.
  await page.getByLabel('Název', { exact: true }).first().fill('Vejce pštrosí');
  assert.equal(await page.getByLabel(/^Kusy/).filter({ visible: true }).count(), 2);
});

await test('what one piece weighs', async () => {
  const each = {
    Rohlík: 43, 'Rohlík tukový': 43, Kaiserka: 55, 'Croissant máslový': 60, Bagel: 95, 'Pita chléb': 60, 'Pita celozrnná': 60, 'Donut s polevou': 60,
    'Vejce vařené': 50, 'Vejce syrové': 50, 'Vejce sázené': 50, 'Vejce ztracené': 50, 'Vaječný bílek': 33, 'Vaječný žloutek': 17, 'Křepelčí vejce': 9, 'Kachní vejce': 70,
    Rajče: 120, Jablko: 150, Banán: 120, Hruška: 170, Broskev: 150, Nektarinka: 140, Pomeranč: 150, Mandarinka: 75, Klementinka: 75, Citron: 60, Kiwi: 75, Kaki: 170, 'Datle medjool': 24,
    'Rýže vařená': null, 'Chléb žitný': null, Jahody: null, 'Párek vepřový': null, Máslo: null,
  };
  const found = await page.evaluate(async (names) => {
    const { basicOffers, pieceOf } = await import('/js/basic-foods.js');
    return Object.fromEntries(names.map((name) => [name, pieceOf(basicOffers(name).find((offer) => offer.name === name))]));
  }, Object.keys(each));
  assert.deepEqual(found, each);
});

await end();
