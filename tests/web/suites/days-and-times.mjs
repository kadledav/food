// When a meal was: other days, midnight, another time zone, the time of a photo.

import assert from 'node:assert/strict';

import { MEALS } from '../lib/diary.mjs';
import { takenAt } from '../lib/photos.mjs';
import { day, sleep, untilTrue, zoneOfAnotherDay } from '../lib/time.mjs';
import { newKey, start } from '../lib/world.mjs';

const {
  page,
  network,
  test,
  end,
  api,
  entries,
  addPhotoEntry,
  photo,
  fresh,
  button,
  dialogButton,
  text,
  noDialog,
  pickPhoto,
  openWords,
  onAnotherPhone,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const write = (where = page) => button('Zapsat', { exact: true }, where).click();

await test('no future day, year shown, any older day, a refused date corrected', async () => {
  await openWords('Nové jídlo', 'polévka');
  await button('Změnit čas').click();
  await page.getByLabel('Den').fill(day(365));
  await write();
  await sleep(500);
  assert.equal(await page.locator('dialog').count(), 1);
  await page.evaluate(() => {
    document.querySelector('#when-date').max = '';
  });
  await write();
  await page.getByText('Budoucí den').waitFor();
  await page.getByLabel('Den').fill('2025-03-05');
  await page.getByLabel('Čas').fill('12:10');
  await write();
  await noDialog();
  await page.getByRole('heading', { name: /Středa 5\. 3\. 2025/ }).waitFor();
  await page.locator('a.meal').waitFor();
  assert.equal((await entries('2025-03-05')).length, 1);
  await fresh();
  await button('Starší').click();
  await page.locator('#older-day').fill('2025-03-05');
  await button('Ukázat').click();
  await page.locator('a.meal').waitFor();
  for (const e of await entries('2025-03-05')) await api('DELETE', '/entries/' + e.id);
  await fresh();
  const user = (await api('GET', '/session')).user.id;
  await page.evaluate(
    async (user) =>
      (await import('/js/device.js')).storeJob({
        key: '00000000-0000-4000-8000-0000000000aa',
        user,
        kind: 'meal',
        state: 'waiting',
        created: Date.now(),
        problem: null,
        note: 'svačina',
        moment: { date: '1999-05-05', time: '10:00' },
        small: null,
        large: null,
      }),
    user,
  );
  await page.reload();
  await button('Upravit').waitFor();
  await button('Upravit').click();
  await page.locator('dialog #note').waitFor();
  assert.equal(await page.locator('dialog #note').inputValue(), 'svačina');
  const den = page.getByLabel('Den');
  if (!(await den.isVisible())) await dialogButton('Změnit čas').click();
  await den.fill(day(0));
  await write();
  await untilTrue(async () => (await entries()).length === 1);
  await noDialog();
});

await test("phone in another day than the server: today is the phone's day", async () => {
  await onAnotherPhone({ timezoneId: zoneOfAnotherDay }, async (q) => {
    const itsDay = await q.evaluate(() => {
      const d = new Date();
      return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    });
    assert.notEqual(itsDay, day());
    await openWords('Nové jídlo', 'polévka', q);
    await write(q);
    await noDialog(q);
    await q.locator('a.meal').waitFor();
    assert.match(await text('h1', q), /^Dnes/);
    assert.equal((await entries(itsDay)).length, 1);
    await q.reload();
    await q.locator('a.meal').waitFor();
    for (const e of await entries(itsDay)) await api('DELETE', '/entries/' + e.id);
  });
});

await test('portion of another phone', async () => {
  const e = await addPhotoEntry({ date: day(0), ...MEALS[3] });
  await onAnotherPhone({}, async (q) => {
    await q.locator('a.meal').click();
    await button('půlka porce', { exact: true }, q).click();
    await untilTrue(async () => (await entries())[0].portion === 0.5);
  });
  await page.reload();
  await page.locator('a.meal').click();
  await page.locator('.portions').waitFor();
  assert.equal(await button('půlka porce', { exact: true }).getAttribute('aria-pressed'), 'true');
  await button('celá porce', { exact: true }).click();
  await untilTrue(async () => (await entries())[0].portion === 1);
  const x = (await entries())[0];
  assert.equal(x.items[0].grams, e.items[0].grams);
});

await test('another day asks for the meal or the time; the kind follows the time', async () => {
  await page.goto(network.url + '/#/den/' + day(-1));
  await page.getByText('Ten den není').waitFor();
  await openWords('Nové jídlo', 'guláš');
  assert.equal(await page.getByLabel('Čas').inputValue(), '');
  await write();
  await page.getByText('Vyber, které jídlo').waitFor();
  await page.getByLabel('Jídlo', { exact: true }).selectOption('dinner');
  assert.equal(await page.getByLabel('Čas').inputValue(), '18:30');
  await write();
  await noDialog();
  const e = await untilTrue(async () => (await entries(-1))[0]);
  assert.equal(e.meal, 'dinner');
  assert.equal(e.time, '18:30');
  await page.locator('a.meal').click();
  await button('Změnit', { exact: true }).click();
  await page.getByLabel('Čas').fill('08:20');
  await button('Uložit').click();
  await page.getByText('Snídaně, včera 8:20').waitFor();
  await button('Změnit', { exact: true }).click();
  await page.getByLabel('Jídlo', { exact: true }).selectOption('lunch');
  await page.getByLabel('Čas').fill('16:00');
  await button('Uložit').click();
  await page.getByText('Oběd, včera 16:00').waitFor();
});

await test('midnight with the app and a sheet open', async () => {
  await onAnotherPhone(
    {},
    async (q) => {
      await openWords('Nové jídlo', 'noční rohlík', q);
      await q.getByText('Dnes 23:59').waitFor();
      await q.clock.fastForward(30_000);
      await q.getByText('Včera 23:59').waitFor();
      await write(q);
      await noDialog(q);
      await q.getByRole('heading', { name: /Včera/ }).waitFor();
      const e = await untilTrue(async () => (await entries())[0]);
      assert.equal(e.time, '23:59');
      await q.locator('a.meal').waitFor();
      await q.getByRole('link', { name: 'Dnes', exact: true }).click();
      await q.getByText('Dnes ještě nic').waitFor();
    },
    (q) => q.clock.install({ time: new Date().setHours(23, 59, 40, 0) }),
  );
});

await test('taken time of a gallery photo offered', async () => {
  await pickPhoto(takenAt(await photo(), `${day(-2)} 19:07:00`));
  await page.getByText('Vyfoceno').waitFor();
  await button('Použít ten čas').click();
  await write();
  await noDialog();
  const e = await untilTrue(async () => (await entries(-2)).find((e) => e.time === '19:07'));
  assert.equal(e.meal, 'dinner');
});

await test('a meal further ahead than tomorrow is in the strip', async () => {
  await api('POST', '/entries', { key: newKey(), date: day(3), time: '12:00', meal: 'lunch', title: 'Z budoucna', items: [{ name: 'chléb', grams: 50, kcal: 120, protein: 4, carbs: 24, fat: 1 }] });
  await fresh();
  const last = page.locator('.strip a').last();
  await untilTrue(async () => (await last.getAttribute('data-focus')) === day(3));
  assert.notEqual(await last.locator('.strip-weekday').innerText(), 'zítra');
  await last.click();
  await page.getByText('Z budoucna').waitFor();
});

await end();
