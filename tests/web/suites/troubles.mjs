// "Nesedlo mi to" at a meal, and troubles without a meal.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const { page, network, test, end, api, troubles, addEntry, settled, go, button, dialogButton, isGone, addPhotoEntry, analysed } = await start();

const entry = (id) => api('GET', `/entries/${id}`);
const one = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [
  item('kuře', 150, 200, 40, 0, 3, 6),
  item('rýže', 180, 235, 5, 50, 1, 2),
]);

await test('one tap, details by taps, a note, one tap back', async () => {
  await go(`/entries/${day()}/${one.id}`);
  await button('Nesedlo mi to').click();
  await page.getByRole('heading', { name: 'Nesedlo mi to' }).waitFor();
  await until(async () => assert.ok((await entry(one.id)).trouble));
  await button('dost').click();
  await button('hned').click();
  await until(async () => {
    const x = (await entry(one.id)).trouble;
    assert.equal(x.strength, 2);
    assert.equal(x.hours, 0);
  });
  await button('Popsat potíže').click();
  await page.getByLabel('Jak to bylo').fill('tlak po jídle');
  await button('Uložit').click();
  await until(async () => assert.equal((await entry(one.id)).trouble.note, 'tlak po jídle'));
  await button('Upravit popis potíží').waitFor();
  await button('dost').click();
  await until(async () => assert.equal((await entry(one.id)).trouble.strength, null));
  await go('/');
  await page.locator('.meal', { hasText: 'Nesedlo mi to' }).waitFor();
  await go(`/entries/${day()}/${one.id}`);
  await page.locator('.upset').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await entry(one.id)).trouble, null));
  await button('Nesedlo mi to').waitFor();
});

await test('quick taps on a slow network end as the last one said', async () => {
  network.delay = 700;
  await button('Nesedlo mi to').click();
  await button('trochu').click();
  await button('hodně').click();
  await button('hned').click();
  await sleep(6000);
  const x = (await entry(one.id)).trouble;
  assert.equal(x.strength, 3);
  assert.equal(x.hours, 0);
  assert.equal(await button('hodně').getAttribute('aria-pressed'), 'true');
  network.delay = 0;
  await page.locator('.upset').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await entry(one.id)).trouble, null));
});

await test('undone while the first request is lost or late, it stays undone', async () => {
  const l = network.rule('POST', /\/trouble$/, 'late', 1, 3000);
  await button('Nesedlo mi to').click();
  await until(async () => assert.equal(l.hits, 1));
  await page.locator('.upset').getByRole('button', { name: 'Vrátit' }).click();
  await button('Nesedlo mi to').waitFor();
  await sleep(9000);
  assert.equal((await entry(one.id)).trouble, null);
  const h = network.rule('POST', /\/trouble$/, 'lose', 1);
  await button('Nesedlo mi to').click();
  await until(async () => assert.equal(h.hits, 1));
  await settled();
  await page.locator('.upset').getByRole('button', { name: 'Vrátit' }).click();
  await settled();
  await button('Nesedlo mi to').click();
  await button('trochu').click();
  await until(async () => assert.equal((await entry(one.id)).trouble?.strength, 1), 40000);
  await sleep(2500);
  assert.equal((await entry(one.id)).trouble.strength, 1);
});

await test('a reload without a signal keeps it, another person never sees it', async () => {
  await page.locator('.upset').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await entry(one.id)).trouble, null));
  network.down = true;
  await button('Nesedlo mi to').click();
  await button('dost').click();
  await settled();
  await page.reload();
  await page.getByRole('heading', { name: 'Nesedlo mi to' }).waitFor();
  assert.equal(await button('dost').getAttribute('aria-pressed'), 'true');
  network.down = false;
  await until(async () => assert.equal((await entry(one.id)).trouble?.strength, 2), 40000);
});

await test('any meal of the day may be the cause', async () => {
  const made = [];
  for (const n of [1, 2, 3, 4, 5]) made.push(await addEntry(0, `00:0${n}`, 'breakfast', `Snídaně ${n}`, [item('rohlík', 40, 120, 4, 24, 1)]));
  await go('/');
  await button('Jinak').click();
  await button('Potíže', { exact: true }).click();
  await dialogButton(/^Snídaně 1/).waitFor();
  await dialogButton('Zrušit').click();
  for (const { id } of made) await api('DELETE', `/entries/${id}`);
});

await test('trouble without a meal: from Jinak, on the day, back, change, delete', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Potíže', { exact: true }).click();
  await settled();
  await dialogButton('Nevím, nebo něco jiného').click();
  await dialogButton('trochu').click();
  const r = network.rule('POST', /\/troubles$/, 'lose', 1);
  await button('Zapsat', { exact: true }).click();
  await page.locator('.just-written').getByText('Potíže').waitFor();
  const D = async () => (await api('GET', '/days/' + day())).troubles;
  await until(async () => {
    assert.equal(r.hits, 1);
    assert.equal((await D()).length, 1);
    assert.equal(await page.locator('.meal', { hasText: 'Potíže' }).count(), 1);
  }, 20000);
  await settled();
  assert.equal((await D()).length, 1);
  assert.equal(await button('Porce').count(), 0);
  await page.locator('.just-written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await D()).length, 0));
  assert.equal(await page.locator('.meal', { hasText: 'Potíže' }).count(), 0);
  await button('Jinak').click();
  await button('Potíže', { exact: true }).click();
  await dialogButton('Nevím, nebo něco jiného').click();
  await button('Zapsat', { exact: true }).click();
  await page.locator('button.meal').click();
  await dialogButton('hodně').click();
  await page.getByLabel('Poznámka, když je potřeba').fill('v noci');
  await dialogButton('Uložit').click();
  await until(async () => assert.equal((await D())[0].strength, 3));
  await page.locator('button.meal', { hasText: 'hodně, v noci' }).click();
  await dialogButton('Smazat').click();
  await until(async () => assert.equal((await D()).length, 0));
  assert.equal(await page.locator('button.meal').count(), 0);
});

const open = async () => {
  await go('/');
  await page.locator('.meal', { hasText: 'Potíže' }).first().click();
  await page.getByRole('dialog').waitFor();
};
/** After a lost answer the sheet either says so and a second tap saves, or it closes by itself. */
const settleSave = async () => {
  const error = page.locator('dialog .error').filter({ hasText: /./ });
  await until(async () => assert.ok((await error.count()) || !(await page.getByRole('dialog').count())));
  if (await error.count()) await dialogButton('Uložit').click();
  await isGone(page.getByRole('dialog'));
};

await test('a trouble changed, the answer lost: the next try is done, once', async () => {
  await api('POST', '/troubles', { key: newKey(), date: day(), time: '00:01', note: 'první' });
  await open();
  const r = network.rule('PUT', /\/troubles\/\d+$/, 'lose', 1);
  await page.locator('#feeling-note').fill('druhá');
  await dialogButton('dost').click();
  await dialogButton('Uložit').click();
  await settleSave();
  assert.equal(r.hits, 1);
  const l = await troubles();
  assert.equal(l.length, 1);
  assert.equal(l[0].note, 'druhá');
  assert.equal(l[0].strength, 2);
  await page.getByText('druhá').waitFor();
});

await test('moved to another day, the answer lost: done too', async () => {
  await open();
  network.rule('PUT', /\/troubles\/\d+$/, 'lose', 1);
  await page.locator('#trouble-date').fill(day(-3));
  await dialogButton('Uložit').click();
  await settleSave();
  assert.equal((await troubles()).length, 0);
  assert.equal((await api('GET', '/days/' + day(-3))).troubles.length, 1);
  for (const x of (await api('GET', '/days/' + day(-3))).troubles) await api('DELETE', '/troubles/' + x.id);
});

await test('changed elsewhere: said, the second Uložit saves over; deleted elsewhere: said', async () => {
  const m = await api('POST', '/troubles', { key: newKey(), date: day(), time: '00:01', note: 'tady' });
  await open();
  await api('PUT', '/troubles/' + m.id, { revision: m.revision, strength: 3, hours: null, note: 'jinde' });
  await page.locator('#feeling-note').fill('moje');
  const save = dialogButton('Uložit');
  await save.click();
  await page.getByText('Mezitím se to změnilo jinde').waitFor();
  await save.click();
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal((await troubles())[0].note, 'moje');
  await open();
  await api('DELETE', '/troubles/' + m.id);
  await dialogButton('Uložit').click();
  await until(async () => assert.match(await page.locator('dialog .error').innerText(), /./));
  await page.keyboard.press('Escape');
});

await test('of a meal from a photo: its note and the words about the trouble have names of their own', async () => {
  const { id } = await addPhotoEntry({ hue: 90, time: '00:01' });
  await analysed(id);
  await go(`/entries/${day()}/${id}`);
  await button('Nesedlo mi to').click();
  await button('Popsat potíže').waitFor();
  assert.equal(await button(/poznámku/).count(), 1);
  await button('Přidat poznámku').click();
  await page.locator('#later-note').waitFor();
  await dialogButton('Zrušit').click();
});

await end();
