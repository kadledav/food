// More photos of meals at once from the gallery: when each was, which are one
// meal, and that nothing is written twice or lost whatever happens.

import assert from 'node:assert/strict';

import { notPhoto, takenAt } from '../lib/photos.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const {
  page, network, test, end, entries, photo, settled, fresh, button, dialogButton, text, reads, noDialog, online, logIn,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

/** A different picture for each, taken at the time "HH:MM" of the day so many days from today; without it nobody knows. */
let hue = 0;
const shot = async (time, offset = -1) => {
  hue = (hue + 37) % 360;
  const plain = await photo({ hue });
  return time ? takenAt(plain, `${day(offset)} ${time}:00`) : plain;
};
const choose = async (files) => {
  await button('Jinak').click();
  const gallery = page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' });
  const [chooser] = await Promise.all([page.waitForEvent('filechooser'), gallery.click()]);
  await chooser.setFiles(files);
};
const thumbnails = page.locator('.photo-meal img');
const isReady = (count) => until(async () => {
  assert.equal(await thumbnails.count(), count);
  assert.equal(await page.locator('.photos .loading').count(), 0);
});
const writeAll = () => button('Zapsat vše').click();
/** What the phone still keeps. */
const kept = () => page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).map(({ kind, state }) => `${kind} ${state}`));
/** "HH:MM meal" of the last two days, after everything has got there. */
const written = async (count) => {
  const found = await until(async () => {
    const all = [...await entries(-1), ...await entries(0)];
    assert.equal(all.length, count);
    assert.deepEqual(await kept(), []);
    return all;
  }, 30_000);
  // Nothing more comes later.
  await sleep(500);
  assert.equal((await entries(-1)).length + (await entries(0)).length, count);
  assert.equal(new Set(found.map(({ analysis }) => analysis.photo.id)).size, count, 'each photo once');
  return found.map(({ time, meal }) => `${time} ${meal}`);
};

await test('four photos in one go, each with its own time, one by one to the server', async () => {
  // How many large photos are open in the phone at once.
  await page.evaluate(() => {
    const { createObjectURL, revokeObjectURL } = URL;
    const open = new Set();
    window.__most = 0;
    URL.createObjectURL = (blob) => {
      const address = createObjectURL.call(URL, blob);
      if (blob instanceof File) open.add(address);
      window.__most = Math.max(window.__most, open.size);
      return address;
    };
    URL.revokeObjectURL = (address) => { open.delete(address); revokeObjectURL.call(URL, address); };
  });
  await choose([await shot('18:40'), await shot('07:50'), await shot('12:10'), await shot('15:30')]);
  await isReady(4);
  assert.match(page.url(), /#\/fotky$/);
  assert.equal(await page.evaluate(() => window.__most), 1, 'made small one at a time');
  assert.match(await text('.photos'), /Snídaně \| včera 7:50 .*Oběd \| včera 12:10 .*Odpolední svačina \| včera 15:30 .*Večeře \| včera 18:40/);
  assert.doesNotMatch(await text('.photos'), /Rozbor vezme/, 'nobody has to count when many are left');
  assert.deepEqual([...await entries(-1), ...await entries(0)], [], 'nothing before it is confirmed');
  await writeAll();
  assert.deepEqual(await written(4), ['07:50 breakfast', '12:10 lunch', '15:30 afternoon_snack', '18:40 dinner']);
  await page.waitForURL(new RegExp(`den/${day(-1)}$`));
});

await test('one photo goes the old way', async () => {
  await choose([await shot('12:10')]);
  await page.locator('.capture-photo img').waitFor();
});

await test('within 20 minutes: one meal, taken apart and joined again, the same plate left out', async () => {
  await choose([await shot('10:50'), await shot('11:05'), await shot('11:15')]);
  await isReady(3);
  assert.equal(await page.locator('.photo-meal').count(), 2, 'counted from the first one, not in a chain');
  await reads(/Dopolední svačina \| včera 10:50 .*Jedno jídlo, 2 fotky.*Oběd \| včera 11:15/, '.photos');
  await button('Rozdělit na víc jídel').click();
  await until(async () => assert.equal(await page.locator('.photo-meal').count(), 3));
  await reads(/Oběd \| včera 11:05/, '.photos');
  await button('Spojit s předchozím').click();
  await until(async () => assert.equal(await page.locator('.photo-meal').count(), 2));
  await button('Vynechat').nth(2).click();
  await reads(/Nezapíše se/, '.photos');
  await writeAll();
  assert.deepEqual(await written(2), ['10:50 morning_snack', '10:50 morning_snack']);
});

await test('photos without a time ask once, for all of them', async () => {
  await choose([await shot(null), await shot('07:50'), await shot(null)]);
  await isReady(3);
  await reads(/Kdy to bylo\? .*2 fotky neříkají, kdy vznikly/, '.photos');
  await writeAll();
  await page.locator('dialog #when-date').waitFor();
  assert.equal(await page.locator('#when-date').inputValue(), day(0));
  await dialogButton('Zrušit').click();
  await noDialog();
  assert.deepEqual([...await entries(-1), ...await entries(0)], [], 'without an answer nothing is written');
  await writeAll();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-meal').selectOption('dinner');
  await dialogButton('Uložit').click();
  assert.deepEqual(await written(3), ['07:50 breakfast', '18:30 dinner', '18:30 dinner']);
});

await test('the time can be changed; a file that is no photo is said', async () => {
  await choose([await shot('07:50'), notPhoto, await shot('12:10')]);
  await isReady(2);
  await reads(/Jedna fotka nejde otevřít/, '.photos');
  await button('Změnit').first().click();
  await page.locator('#when-date').fill(day(0));
  await dialogButton('Uložit').click();
  await reads(/Snídaně \| dnes 7:50/, '.photos');
  await writeAll();
  assert.deepEqual(await written(2), ['12:10 lunch', '07:50 breakfast']);
  await page.waitForURL(/#\/(den\/.*)?$/);
});

await test('more than ten: the first ten, and it is said', async () => {
  const files = [];
  for (let n = 0; n < 12; n++) files.push(await shot(`${String(6 + n).padStart(2, '0')}:00`));
  await choose(files);
  await isReady(10);
  await reads(/Najednou jde 10 fotek\. 2 zbylé vyber potom/, '.photos');
});

await test('leaving asks; thrown away is gone', async () => {
  await choose([await shot('07:50'), await shot('12:10')]);
  await isReady(2);
  await page.getByRole('link', { name: 'Zahodit' }).click();
  await dialogButton('Nechat').click();
  await noDialog();
  await isReady(2);
  await page.getByRole('link', { name: 'Zahodit' }).click();
  await dialogButton('Zahodit').click();
  await page.locator('.left').waitFor();
  assert.deepEqual(await kept(), []);
  await fresh();
  assert.match(page.url(), /#\/$/);
});

await test('two quick taps write each once', async () => {
  await choose([await shot('07:50'), await shot('12:10')]);
  await isReady(2);
  await button('Zapsat vše').dblclick();
  await written(2);
});

await test('the app is closed before it is confirmed: all is there again, also what was chosen', async () => {
  await choose([await shot('07:50'), await shot('12:10'), await shot('12:15')]);
  await isReady(3);
  await button('Vynechat').last().click();
  await reads(/Nezapíše se/, '.photos');
  await page.goto('about:blank');
  await page.goto(`${network.url}/#/`);
  await page.waitForURL(/#\/fotky$/);
  await isReady(3);
  await reads(/Nezapíše se/, '.photos');
  await writeAll();
  assert.deepEqual(await written(2), ['07:50 breakfast', '12:10 lunch']);
});

await test('the app is closed while the photos are made ready: the ready ones stay, the rest is said', async () => {
  // The third one never gets ready.
  await page.evaluate(() => {
    const { decode } = HTMLImageElement.prototype;
    let count = 0;
    HTMLImageElement.prototype.decode = function () {
      if (this.src.startsWith('blob:')) count += 1;
      return count > 2 ? new Promise(() => {}) : decode.call(this);
    };
  });
  await choose([await shot('07:50'), await shot('12:10'), await shot('15:30'), await shot('18:40')]);
  await reads(/Připravuju 3\. fotku z 4/, '.photos');
  await until(async () => assert.equal((await kept()).length, 2));
  await page.reload();
  await isReady(2);
  await reads(/Příprava se přerušila, 2 fotky z vybraných tu chybí/, '.photos');
  await writeAll();
  assert.deepEqual(await written(2), ['07:50 breakfast', '12:10 lunch']);
});

await test('the app is closed in the middle of writing: what went is a meal, the rest is here', async () => {
  await choose([await shot('07:50'), await shot('12:10'), await shot('15:30'), await shot('18:40')]);
  await isReady(4);
  // The database takes two of them as meals and then no more.
  await page.evaluate(() => {
    const { put } = IDBObjectStore.prototype;
    const { open } = IDBFactory.prototype;
    const seen = new Set();
    let isDead = false;
    IDBFactory.prototype.open = function (...given) { return isDead ? {} : open.apply(this, given); };
    IDBObjectStore.prototype.put = function (job) {
      if (job.kind === 'meal') seen.add(job.key);
      if (seen.size >= 2) isDead = true;
      return put.call(this, job);
    };
  });
  network.down = true;
  button('Zapsat vše').click().catch(() => {});
  await until(async () => assert.ok(await page.evaluate(() => document.querySelector('.photos [aria-busy]') !== null)));
  await sleep(700);
  network.down = false;
  await page.goto('about:blank');
  await page.goto(`${network.url}/#/`);
  await page.waitForURL(/#\/fotky$/);
  await isReady(2);
  await until(async () => assert.equal((await entries(-1)).length, 2));
  await writeAll();
  assert.deepEqual(await written(4), ['07:50 breakfast', '12:10 lunch', '15:30 afternoon_snack', '18:40 dinner']);
});

await test('no signal: said before, all wait, a reload, then each once', async () => {
  await choose([await shot('07:50', 0), await shot('12:10', 0), await shot('12:14', 0)]);
  await isReady(3);
  network.down = true;
  await page.reload();
  await isReady(3);
  await reads(/Bez signálu se neví, kolik rozborů dnes zbývá/, '.photos');
  await writeAll();
  await page.locator('.counting, .queued').nth(2).waitFor();
  await page.reload();
  await page.locator('.counting, .queued').nth(2).waitFor();
  assert.deepEqual(await entries(), []);
  network.down = false;
  await online();
  assert.deepEqual(await written(3), ['07:50 breakfast', '12:10 lunch', '12:10 lunch']);
});

await test('lost answers, also of two photos of one meal: each once', async () => {
  await choose([await shot('12:10', 0), await shot('12:14', 0), await shot('12:16', 0)]);
  await isReady(3);
  network.rule('POST', /entries\/analyse/, 'lose', 2);
  await writeAll();
  await written(3);
  await settled();
  assert.equal(await page.locator('.meal').count(), 3);
});

await test('the login ends: they wait for the same person', async () => {
  await choose([await shot('07:50', 0), await shot('12:10', 0)]);
  await isReady(2);
  await page.context().clearCookies();
  await writeAll();
  await logIn();
  await written(2);
});

await end();
