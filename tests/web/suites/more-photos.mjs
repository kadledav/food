// More photos at once from the gallery: when each was, which are one meal with
// one analysis, and that nothing is written twice or lost whatever happens.

import assert from 'node:assert/strict';

import { notPhoto, takenAt } from '../lib/photos.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const {
  api, startOver, page, network, test, end, entries, photo, settled, fresh, button, dialogButton, text, reads, noDialog, online, logIn,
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
/** How many photos an entry has. */
const photosIn = ({ analysis: { photo: first, more_photos: more } }) => (first ? 1 : 0) + more.length;
/** "HH:MM meal" of the last two days, and "xN" of N photos, after everything has got there. */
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
  return found.map((entry) => `${entry.time} ${entry.meal}${photosIn(entry) > 1 ? ` x${photosIn(entry)}` : ''}`);
};
const choice = (name) => page.locator('.one-or-each').getByRole('button', { name });
const isChosen = (name) => until(async () => assert.equal(await choice(name).getAttribute('aria-pressed'), 'true'));
const groups = (count) => until(async () => assert.equal(await page.locator('.photo-meal').count(), count));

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

await test('taken within 20 minutes: one meal with all of its photos and one analysis', async () => {
  const before = (await api('GET', '/session')).analyses.spent;
  await choose([await shot('10:50'), await shot('11:05'), await shot('11:15')]);
  await isReady(3);
  await groups(2);
  await reads(/Dopolední svačina \| včera 10:50 .*stejný talíř jen jednou.*Oběd \| včera 11:15/, '.photos');
  await isChosen('Jedno jídlo');
  await writeAll();
  await reads(/Zapsáno: 2 jídla na včerejšek/, 'body');
  assert.deepEqual(await written(2), ['10:50 morning_snack x2', '11:15 lunch']);
  assert.equal((await api('GET', '/session')).analyses.spent, before + 2);
  // The entry shows both, and each can be seen whole.
  const [{ id }] = await entries(-1);
  await page.goto(`${network.url}/#/zaznam/${day(-1)}/${id}`);
  await until(async () => assert.equal(await page.locator('.entry-photo img').evaluateAll((images) => images.filter((image) => image.naturalWidth > 500).length), 2));
  await button('Ukázat celou fotku 2 z 2').click();
  await page.locator('dialog .whole-photo img').waitFor();
});

await test('each on its own by one tap, and back; one is left out', async () => {
  await choose([await shot('12:00'), await shot('12:05'), await shot('12:09')]);
  await isReady(3);
  await groups(1);
  await choice('Každá zvlášť').click();
  await groups(3);
  await isChosen('Každá zvlášť');
  await reads(/Oběd \| včera 12:05/, '.photos');
  await choice('Jedno jídlo').click();
  await groups(1);
  await choice('Každá zvlášť').click();
  await groups(3);
  await button('Vynechat').nth(2).click();
  await reads(/Nezapíše se/, '.photos');
  await writeAll();
  assert.deepEqual(await written(2), ['12:00 lunch', '12:05 lunch']);
});

await test('how many photos the two buttons are about can be seen', async () => {
  await choose([await shot('12:00'), await shot('12:05')]);
  await isReady(2);
  await page.locator('.one-or-each').getByText('2 fotky', { exact: true }).waitFor();
});

await test('photos far apart are joined by one tap', async () => {
  await choose([await shot('12:00'), await shot('13:10'), await shot('18:40'), await shot(null)]);
  await isReady(4);
  await groups(4);
  assert.equal(await button('Patří k předchozímu jídlu').count(), 2, 'not of the dinner');
  await button('Patří k předchozímu jídlu').first().click();
  await groups(3);
  // Who does not see it hears what has become of them.
  await until(async () => assert.equal(await page.evaluate(() => document.activeElement?.textContent), 'Jedno jídlo'));
  // What one of them says about the time counts for the other too.
  await until(async () => assert.doesNotMatch(await text('.photos'), /Kdy to bylo/));
  await writeAll();
  assert.deepEqual(await written(3), ['12:00 lunch x2', '13:10 lunch', '18:40 dinner']);
});

await test('five taken together: no meal has so many, until one is left out', async () => {
  const files = [];
  for (let n = 0; n < 5; n++) files.push(await shot(`12:0${n}`));
  await choose(files);
  await isReady(5);
  await reads(/nejvýš 4 fotky\. Takhle se každá počítá zvlášť/, '.photos');
  await isChosen('Každá zvlášť');
  assert.equal(await choice('Jedno jídlo').isDisabled(), true);
  await page.locator('.one-or-each').getByText(/nejvýš 4 fotky/).waitFor();
  const looks = (name) => choice(name).evaluate((element) => getComputedStyle(element).borderTopStyle);
  assert.notEqual(await looks('Jedno jídlo'), await looks('Každá zvlášť'), 'it looks as what cannot be chosen');
  await page.locator('.one-or-each').getByText('5 fotek', { exact: true }).waitFor();
  await button('Vynechat').last().click();
  await page.locator('.one-or-each').getByText('4 fotky', { exact: true }).waitFor();
  await isChosen('Jedno jídlo');
  await writeAll();
  assert.deepEqual(await written(1), ['12:00 lunch x4']);
});

await test('photos without a time ask once, for all of them', async () => {
  await choose([await shot(null), await shot('07:50'), await shot(null)]);
  await isReady(3);
  await reads(/Kdy to bylo\? .*2 fotky neříkají, kdy vznikly/, '.photos');
  await choice('Jedno jídlo').click();
  await isChosen('Jedno jídlo');
  await writeAll();
  await page.locator('dialog #when-date').waitFor();
  // Nothing is being written yet, and what is missing is said at its field.
  assert.equal(await page.locator('.photos .primary').textContent(), 'Zapsat vše');
  await dialogButton('Uložit').click();
  await page.locator('#when-meal[aria-invalid="true"] + .error').getByText('Vyber, které jídlo to bylo').waitFor();
  assert.equal(await page.locator('#when-date').inputValue(), day(0));
  await dialogButton('Zrušit').click();
  await noDialog();
  assert.deepEqual([...await entries(-1), ...await entries(0)], [], 'without an answer nothing is written');
  await writeAll();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-meal').selectOption('dinner');
  await dialogButton('Uložit').click();
  assert.deepEqual(await written(2), ['07:50 breakfast', '18:30 dinner x2']);
});

await test('photos without a time are no meal of one until the person says so', async () => {
  await choose([await shot(null), await shot(null)]);
  await isReady(2);
  await isChosen('Každá zvlášť');
  await groups(1);
  await button('Vybrat den').click();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-meal').selectOption('dinner');
  await dialogButton('Uložit').click();
  await groups(2);
  await writeAll();
  assert.deepEqual(await written(2), ['18:30 dinner', '18:30 dinner']);
});

await test('a photo that gets ready while a button is being tapped does not take the tap', async () => {
  await choose([await shot(null), await shot(null)]);
  await isReady(2);
  const { buffer } = await shot(null);
  await choice('Jedno jídlo').hover();
  await page.mouse.down();
  await page.evaluate(async ([data, date]) => {
    const { addPhotos, batch, isPreparing } = await import('/js/batch.js');
    const next = new File([Uint8Array.from(atob(data), (one) => one.charCodeAt(0))], 'photo.jpg', { type: 'image/jpeg' });
    addPhotos([next], date);
    while (isPreparing()) await new Promise((resolve) => { batch.addEventListener('change', resolve, { once: true }); });
  }, [buffer.toString('base64'), day(0)]);
  // Long enough to be drawn, if it were not for the finger.
  await sleep(300);
  await page.mouse.up();
  await isReady(3);
  await isChosen('Jedno jídlo');
  await reads(/3 fotky neříkají, kdy vznikly/, '.photos');
});

await test('a photo is joined to the meal that was drawn before it, not to one that got ready meanwhile', async () => {
  await choose([await shot('12:00'), await shot('13:20')]);
  await isReady(2);
  const { buffer } = await shot('12:40');
  await button('Patří k předchozímu jídlu').hover();
  await page.mouse.down();
  await page.evaluate(async ([data, date]) => {
    const { addPhotos, batch, isPreparing } = await import('/js/batch.js');
    addPhotos([new File([Uint8Array.from(atob(data), (one) => one.charCodeAt(0))], 'photo.jpg', { type: 'image/jpeg' })], date);
    while (isPreparing()) await new Promise((resolve) => { batch.addEventListener('change', resolve, { once: true }); });
  }, [buffer.toString('base64'), day(-1)]);
  await sleep(300);
  await page.mouse.up();
  await reads(/^Mezitím přibyla další fotka\. Podívej se, k.čemu tahle patří\.$/, '#notice');
  await isReady(3);
  await groups(3);
});

await test('what was said about the photos holds also for one that is made ready only then', async () => {
  // The third one waits until the page is told to go on.
  await page.evaluate(() => {
    const { toBlob } = HTMLCanvasElement.prototype;
    const { createObjectURL } = URL;
    let files = 0;
    const wait = new Promise((resolve) => { window.__goOn = resolve; });
    URL.createObjectURL = (blob) => { files += blob instanceof File; return createObjectURL.call(URL, blob); };
    HTMLCanvasElement.prototype.toBlob = function (...given) { (files < 3 ? Promise.resolve() : wait).then(() => toBlob.apply(this, given)); };
  });
  await choose([await shot(null), await shot(null), await shot(null)]);
  await until(async () => assert.equal(await thumbnails.count(), 2));
  await isChosen('Každá zvlášť');
  await choice('Jedno jídlo').click();
  await isChosen('Jedno jídlo');
  await page.evaluate(() => window.__goOn());
  await isReady(3);
  assert.equal(await choice('Jedno jídlo').getAttribute('aria-pressed'), 'true');
  await writeAll();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-meal').selectOption('dinner');
  await dialogButton('Uložit').click();
  assert.deepEqual(await written(1), ['18:30 dinner x3']);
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
  await page.locator('.counting, .queued').nth(1).waitFor();
  await page.reload();
  await page.locator('.counting, .queued').nth(1).waitFor();
  assert.deepEqual(await entries(), []);
  network.down = false;
  await online();
  assert.deepEqual(await written(2), ['07:50 breakfast', '12:10 lunch x2']);
});

await test('lost answers: each meal once, with all of its photos', async () => {
  await choose([await shot('12:10', 0), await shot('12:14', 0), await shot('18:16', -1)]);
  await isReady(3);
  network.rule('POST', /entries\/analyse/, 'lose', 2);
  await writeAll();
  assert.deepEqual(await written(2), ['18:16 dinner', '12:10 lunch x2']);
  await settled();
});

await test('the app is closed just when two photos become one meal: both are still here, or both went', async () => {
  for (const isStored of [false, true]) {
    await choose([await shot('12:10'), await shot('12:14')]);
    await isReady(2);
    network.down = true;
    // The database stops before that one step, or right after it.
    await page.evaluate((isStored) => {
      const { put } = IDBObjectStore.prototype;
      const { open } = IDBFactory.prototype;
      let isDead = false;
      IDBFactory.prototype.open = function (...given) { return isDead ? {} : open.apply(this, given); };
      IDBObjectStore.prototype.put = function (job) {
        const isMeal = job.kind === 'meal';
        if (isMeal) isDead = true;
        const asked = put.call(this, job);
        if (isMeal && !isStored) this.transaction.abort();
        return asked;
      };
    }, isStored);
    button('Zapsat vše').click().catch(() => {});
    await sleep(700);
    await page.goto('about:blank');
    await page.goto(`${network.url}/#/`);
    if (isStored) assert.deepEqual((await kept()).map((job) => job.split(' ')[0]), ['meal']);
    else assert.deepEqual(await kept(), ['photo draft', 'photo draft']);
    network.down = false;
    if (!isStored) {
      await page.waitForURL(/#\/fotky$/);
      await isReady(2);
      await writeAll();
    }
    await online();
    assert.deepEqual(await written(isStored ? 2 : 1), Array(isStored ? 2 : 1).fill('12:10 lunch x2'));
    await fresh();
  }
});

await test('two windows with the same photos write them once', async () => {
  await choose([await shot('12:10'), await shot('12:14')]);
  await isReady(2);
  const other = await page.context().newPage();
  await other.goto(`${network.url}/#/fotky`);
  await other.locator('.photo-meal img').nth(1).waitFor();
  await writeAll();
  await written(1);
  await other.locator('.one-or-each').getByRole('button', { name: 'Každá zvlášť' }).click();
  await other.getByText('Žádná fotka tu nečeká.').waitFor();
  await other.getByRole('button', { name: 'Zapsat vše' }).click();
  await other.getByText('Fotky už jsou vyřízené v jiném okně.').waitFor();
  await settled();
  assert.deepEqual(await written(1), ['12:10 lunch x2']);
  // Both at the same moment: one of them wins with all.
  await startOver();
  await choose([await shot('12:10'), await shot('12:14')]);
  await isReady(2);
  await other.goto(`${network.url}/#/fotky`);
  await other.reload();
  await other.locator('.photo-meal img').nth(1).waitFor();
  await Promise.all([other, page].map((one) => one.getByRole('button', { name: 'Zapsat vše' }).evaluate((element) => { setTimeout(() => element.click(), 1000 - (Date.now() % 1000)); })));
  await until(async () => assert.equal((await entries(-1)).length, 1));
  await sleep(1500);
  assert.deepEqual(await written(1), ['12:10 lunch x2']);
  await other.close();
});

await test('a tap on a photo just while all are being written takes nothing back', async () => {
  for (const wait of [5, 20, 60]) {
    await startOver();
    await choose([await shot('07:50'), await shot('10:30'), await shot('12:10'), await shot('15:30'), await shot('18:40')]);
    await isReady(5);
    network.down = true;
    await page.evaluate(async (wait) => {
      const named = (name) => [...document.querySelectorAll('button')].find((one) => one.textContent === name);
      const out = named('Vynechat');
      named('Zapsat vše').click();
      await new Promise((resolve) => { setTimeout(resolve, wait); });
      out.click();
    }, wait);
    await until(async () => assert.deepEqual(await kept(), Array(5).fill('meal waiting')));
    await sleep(300);
    assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('meal').length), 5, `after ${wait} ms the page knows all`);
    network.down = false;
    await online();
    assert.equal((await written(5)).length, 5);
  }
});

await test('a meal that does not get through lets the others go first', async () => {
  await choose([await shot('12:10'), await shot('12:14'), await shot('15:30'), await shot('18:40')]);
  await isReady(4);
  // The whole time of an upload in a moment.
  await page.evaluate(() => {
    const { setTimeout: real } = window;
    window.setTimeout = (what, ms, ...given) => real(what, ms === 200_000 ? 1500 : ms, ...given);
  });
  const stuck = network.rule('POST', /entries\/analyse\?.*photos=/, 'hold', 99);
  await writeAll();
  await until(async () => assert.deepEqual((await entries(-1)).map(({ time }) => time).sort(), ['15:30', '18:40']), 15_000);
  assert.deepEqual(await kept(), ['meal waiting']);
  assert(stuck.hits > 0);
  stuck.times = 0;
  await page.evaluate(() => dispatchEvent(new Event('online')));
  assert.deepEqual((await written(3)).sort(), ['12:10 lunch x2', '15:30 afternoon_snack', '18:40 dinner']);
});

await test('the photos of one meal are small enough together for a slow signal', async () => {
  // As fine a picture as a photo can hardly be: noise all over the plate.
  const fine = async (time, seed) => {
    const data = await page.evaluate((seed) => {
      const canvas = Object.assign(document.createElement('canvas'), { width: 2400, height: 3200 });
      const pen = canvas.getContext('2d');
      pen.fillStyle = '#7a6a55';
      pen.fillRect(0, 0, 2400, 3200);
      pen.fillStyle = '#f4f1ea';
      pen.arc(1200, 1600, 1000, 0, 7);
      pen.fill();
      const pixels = pen.getImageData(0, 0, 2400, 3200);
      let state = seed;
      for (let at = 0; at < pixels.data.length; at++) {
        state = (state * 1103515245 + 12345) % 2147483648;
        if (at % 4 !== 3) pixels.data[at] += (state >> 16) % 120 - 60;
      }
      pen.putImageData(pixels, 0, 0);
      return canvas.toDataURL('image/jpeg', 0.9).split(',')[1];
    }, seed);
    return takenAt({ buffer: Buffer.from(data, 'base64') }, `${day(-1)} ${time}:00`);
  };
  await choose([await fine('12:10', 1), await fine('12:11', 2), await fine('12:12', 3), await fine('12:13', 4)]);
  await isReady(4);
  const bytes = await page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).reduce((sum, { small, large }) => sum + small.byteLength + large.byteLength, 0));
  assert(bytes <= 1_200_000, `${bytes} bytes`);
  await writeAll();
  assert.deepEqual(await written(1), ['12:10 lunch x4']);
});

await test('what 0.7.0 has left in the phone: photos not confirmed and meals not sent', async () => {
  const pictures = [];
  for (let n = 0; n < 6; n++) pictures.push((await shot(null)).buffer.toString('base64'));
  await page.goto(`${network.url}/api/session`);
  await page.evaluate(async ([pictures, date]) => {
    const { user } = await (await fetch('/api/session')).json();
    const bytes = (text) => Uint8Array.from(atob(text), (one) => one.charCodeAt(0)).buffer;
    const { storeJob } = await import('/js/device.js');
    const { reduced } = await import('/js/picture.js');
    const make = async (index, about) => {
      const { small, large } = await reduced(new File([bytes(pictures[index])], 'a.jpg'));
      const created = Date.now() - 10_000 + index;
      await storeJob({ key: `old-${created}-${index}`, user: user.id, created, problem: null, tried: false, turn: 1, note: '', small: await small.arrayBuffer(), large: await large.arrayBuffer(), ...about });
    };
    const draft = (place, time) => ({
      kind: 'photo', state: 'draft', place, taken: time ? { date, time } : null, moment: time ? { date, time } : { date }, apart: false, out: false,
    });
    await make(0, draft(0, '12:10'));
    await make(1, draft(1, '12:14'));
    await make(2, draft(2, null));
    await make(3, draft(3, null));
    await make(4, { kind: 'meal', state: 'waiting', moment: { date, time: '07:50', meal: 'breakfast' } });
    await make(5, { kind: 'meal', state: 'waiting', tried: true, moment: { date, time: '07:55', meal: 'breakfast' } });
  }, [pictures, day(-1)]);
  await page.goto(`${network.url}/#/fotky`);
  await isReady(4);
  await reads(/Kdy to bylo\?/, '.photos');
  const chosen = await page.locator('.one-or-each [aria-pressed="true"]').allTextContents();
  assert.deepEqual(chosen, ['Každá zvlášť', 'Jedno jídlo']);
  await writeAll();
  await page.locator('#when-date').fill(day(-1));
  await page.locator('#when-meal').selectOption('dinner');
  await dialogButton('Uložit').click();
  assert.deepEqual((await written(5)).sort(), ['07:50 breakfast', '07:55 breakfast', '12:10 lunch x2', '18:30 dinner', '18:30 dinner']);
});

await test('taken back before it was sent: the whole meal can come again', async () => {
  await choose([await shot('08:00'), await shot('12:10'), await shot('12:14')]);
  await isReady(3);
  network.down = true;
  await writeAll();
  // The breakfast is tried first, so the lunch has not left the phone.
  await until(async () => assert.equal((await kept()).length, 2));
  await page.locator('.queued', { hasText: '12:10' }).getByRole('button', { name: 'Smazat' }).click();
  await until(async () => assert.equal((await kept()).length, 1));
  await page.locator('.just-written').getByRole('button', { name: 'Vrátit' }).click();
  await until(async () => assert.equal((await kept()).length, 2));
  network.down = false;
  await online();
  assert.deepEqual(await written(2), ['08:00 breakfast', '12:10 lunch x2']);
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
