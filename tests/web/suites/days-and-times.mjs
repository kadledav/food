// When a meal was: other days, midnight, another time zone, the time of a photo.

import assert from 'node:assert/strict';

import { MEALS } from '../lib/diary.mjs';
import { day, sleep, untilTrue } from '../lib/time.mjs';
import { start, NAME } from '../lib/world.mjs';

const {
  page,
  network,
  newPhone,
  test,
  end,
  api,
  entries,
  addPhotoEntry,
  fresh,
  button,
  noDialog,
  choosePhoto,
  openWords,
  logIn,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const write = (where = page) => button('Zapsat', { exact: true }, where).click();
const gallery = async (file, where = page) => {
  await button('Jinak', {}, where).click();
  await choosePhoto(file, where.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }), where);
};
/** Another phone of the same person, with a clock or a size of its own. */
const phone = async (options, body) => {
  const other = await newPhone(options);
  try {
    await body(await other.newPage());
  } finally {
    await other.close();
  }
};
const logInHere = async (where) => {
  await logIn(NAME, where);
  await where.locator('.left').waitFor();
};

await test('no future day, year shown, any older day, a refused date corrected', async () => {
  await openWords('Nové jídlo', 'polévka');
  await button('Změnit čas').click();
  await page.getByLabel('Den').fill('2027-12-24');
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
  await page.getByRole('heading', { name: /Středa 5. března 2025/ }).waitFor();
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
    (user) =>
      new Promise((r) => {
        const o = indexedDB.open('food', 1);
        o.onsuccess = () => {
          const x = o.result.transaction('meals', 'readwrite');
          x.objectStore('meals').put({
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
          });
          x.oncomplete = () => {
            o.result.close();
            r();
          };
        };
      }),
    user,
  );
  await page.reload();
  await button('Upravit').waitFor();
  await button('Upravit').click();
  await page.locator('dialog #note').waitFor();
  assert.equal(await page.locator('dialog #note').inputValue(), 'svačina');
  const den = page.getByLabel('Den');
  if (!(await den.isVisible())) await page.locator('dialog').getByRole('button', { name: 'Změnit čas' }).click();
  await den.fill(day(0));
  await write();
  await untilTrue(async () => (await entries()).length === 1);
  await noDialog();
});

await test("phone ahead of the server: today is the phone's day", async () => {
  // Whichever of them is on another day than the server.
  const zone = new Date().getUTCHours() >= 10 ? 'Pacific/Kiritimati' : 'Pacific/Pago_Pago';
  await phone({ timezoneId: zone }, async (q) => {
    await q.goto(network.url);
    await logInHere(q);
    const day = await q.evaluate(() => {
      const d = new Date();
      return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    });
    assert.notEqual(day, day(0));
    await openWords('Nové jídlo', 'polévka', q);
    await write(q);
    await noDialog(q);
    await q.locator('a.meal').waitFor();
    assert.equal(
      await q
        .locator('h1')
        .first()
        .innerText()
        .then((x) => x.split('\n')[0]),
      'Dnes',
    );
    assert.equal((await entries(day)).length, 1);
    await q.reload();
    await q.locator('a.meal').waitFor();
    for (const e of await entries(day)) await api('DELETE', '/entries/' + e.id);
  });
});

await test('portion of another phone', async () => {
  const e = await addPhotoEntry({ date: day(0), ...MEALS[3] });
  await phone({}, async (q) => {
    await q.goto(network.url);
    await logInHere(q);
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
  await button('Změnit').click();
  await page.getByLabel('Čas').fill('08:20');
  await button('Uložit').click();
  await page.getByText('Snídaně, včera 8:20').waitFor();
  await button('Změnit').click();
  await page.getByLabel('Jídlo', { exact: true }).selectOption('lunch');
  await page.getByLabel('Čas').fill('16:00');
  await button('Uložit').click();
  await page.getByText('Oběd, včera 16:00').waitFor();
});

await test('midnight with the app and a sheet open', async () => {
  await phone({}, async (q) => {
    const at = new Date();
    at.setHours(23, 59, 40, 0);
    await q.clock.install({ time: at });
    await q.goto(network.url);
    await logInHere(q);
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
  });
});

await test('taken time of a gallery photo offered', async () => {
  await gallery('taken.jpg');
  await page.getByText('Vyfoceno').waitFor();
  await button('Použít ten čas').click();
  await write();
  await noDialog();
  const e = await untilTrue(async () => (await entries('2026-12-22')).find((e) => e.time === '19:07'));
  assert.equal(e.meal, 'dinner');
});

await end();
