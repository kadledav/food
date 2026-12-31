// Keys for shortcuts of an iPhone: the secret of a key is shown once and is
// nowhere else, and the guide says what docs/zkratky.md does.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { until } from '../lib/time.mjs';
import { engine, start } from '../lib/world.mjs';

/**
 * The browsers of the tests copy at any time, Safari only while it handles a
 * tap: here too nothing is copied outside of a click of the person.
 */
const copyAsSafari = (phone) => phone.addInitScript(() => {
  // An empty page has none.
  if (!window.Clipboard) return;
  const isTap = () => window.event?.type === 'click' && window.event.isTrusted;
  const { writeText } = Clipboard.prototype;
  Clipboard.prototype.writeText = function write(text) {
    return isTap() ? writeText.call(this, text) : Promise.reject(new DOMException('no tap', 'NotAllowedError'));
  };
  const { execCommand } = Document.prototype;
  Document.prototype.execCommand = function run(...command) {
    return isTap() && execCommand.apply(this, command);
  };
});

const {
  context, page, network, test, end, log, api, settled, go, goAnew, button, link, dialogButton, text, reads, noDialog, setHidden, onAnotherPhone,
} = await start({ serviceWorkers: 'allow', prepare: copyAsSafari });

// Without a window nobody could answer its question.
if (engine === 'chromium') await context.grantPermissions(['clipboard-read', 'clipboard-write']);

/** All that the page says and asks for, as it goes. */
const said = [];
page.on('console', (message) => said.push(message.text()));
page.on('request', (request) => said.push(request.url(), JSON.stringify(request.headers())));

const keys = () => api('GET', '/shortcut-keys');
const forgetKeys = async () => { for (const { id } of await keys()) await api('DELETE', `/shortcut-keys/${id}`); };
/** What the shortcut gets for a key. */
const today = async (secret) => (await fetch(`${network.url}/api/quick/today`, { headers: { authorization: `Bearer ${secret}` } })).json();
const secret = page.locator('.secret');
/** Makes a key on the screen that is shown and returns what is to be copied. */
const make = async () => {
  const more = page.getByText('Další klíč');
  if (await more.count()) await more.click();
  await button('Vytvořit klíč').click();
  await secret.waitFor();
  return secret.textContent();
};
/** What the next app would get. */
const pasted = async () => {
  await page.evaluate(() => {
    const field = document.createElement('textarea');
    field.id = 'pasted';
    document.body.append(field);
    field.focus();
  });
  await page.keyboard.press('ControlOrMeta+V');
  const found = await page.locator('#pasted').inputValue();
  await page.evaluate(() => document.getElementById('pasted').remove());
  return found;
};

/** Where in everything that the browser keeps the text is. */
const placesOf = (wanted) => page.evaluate(async (wanted) => {
  const found = [];
  const look = (place, value) => { if (String(value).includes(wanted)) found.push(place); };
  look('localStorage', JSON.stringify({ ...localStorage }));
  look('sessionStorage', JSON.stringify({ ...sessionStorage }));
  look('address', location.href);
  look('history', JSON.stringify(history.state));
  look('cookies', document.cookie);
  look('name', window.name + document.title);
  look('requests', JSON.stringify(performance.getEntries()));
  for (const { name } of await indexedDB.databases()) {
    const database = await new Promise((resolve, reject) => {
      const opening = indexedDB.open(name);
      opening.onsuccess = () => resolve(opening.result);
      opening.onerror = reject;
    });
    for (const store of database.objectStoreNames) {
      const all = await new Promise((resolve, reject) => {
        const reading = database.transaction(store).objectStore(store).getAll();
        reading.onsuccess = () => resolve(reading.result);
        reading.onerror = reject;
      });
      look('indexedDB', JSON.stringify(all));
    }
    database.close();
  }
  for (const name of await caches.keys()) {
    const cache = await caches.open(name);
    for (const request of await cache.keys()) look('cache', request.url + await (await cache.match(request)).text());
  }
  return found;
}, wanted);

await test('a key is made, shown once and copied by a tap', async () => {
  await go('/settings');
  await page.getByRole('heading', { name: 'Rychlý zápis z iPhonu' }).waitFor();
  await link('Klíč a návod').click();
  await page.getByRole('heading', { name: 'Rychlý zápis z iPhonu', level: 1 }).waitFor();
  assert.equal(await page.getByLabel('Název klíče').inputValue(), 'Telefon');
  const key = await make();
  assert.match(key, /^[0-9a-f]{64}$/);
  await reads(/Zkopíruj si ho hned, podruhé už ho neuvidíš\./);
  assert.match(await text('.own-keys'), /^Telefon \| Nepoužitý, vytvořený dnes /);
  await button('Zkopírovat klíč').click();
  await reads(/Klíč je zkopírovaný\./, '#notice');
  assert.equal(await pasted(), key);

  // It is copied, so nothing is asked, and it is not there any more.
  await link('Zpět').click();
  await link('Klíč a návod').click();
  await page.locator('.own-keys li').waitFor();
  assert.equal(await secret.count(), 0);
  assert.ok(!(await page.content()).includes(key));
  assert.equal((await today(key)).ok, true);
});

await test('the key stays nowhere: storage, cache of the service worker, addresses, logs', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  await page.evaluate(() => navigator.serviceWorker.ready);
  await until(async () => assert.ok(await page.evaluate(async () => (await caches.keys()).length > 0), 'no cache yet'));
  said.length = 0;
  const key = await make();
  await button('Zkopírovat klíč').click();
  await reads(/zkopírovaný/, '#notice');
  await today(key);
  // The app goes to the background and back, which is when it stores things.
  await setHidden(true);
  await setHidden(false);
  await settled();
  assert.deepEqual(await placesOf(key), []);
  assert.equal(await secret.textContent(), key, 'still on the screen');
  await link('Zpět').click();
  await page.getByRole('heading', { name: 'Nastavení' }).waitFor();
  assert.deepEqual(await placesOf(key), []);
  assert.ok(said.length > 0);
  // The answer to the page is the only place where it was.
  assert.ok(!said.some((one) => one.includes(key)), 'the console or a request');
  assert.ok(!log().includes(key), 'the log of the server');
  assert.ok(!JSON.stringify(await context.storageState()).includes(key));

  // Would the search find it at all?
  await page.evaluate(async (key) => {
    localStorage.setItem('probe', key);
    sessionStorage.setItem('probe', key);
    await (await caches.open((await caches.keys())[0])).put('/probe', new Response(key));
    await new Promise((resolve) => {
      const opening = indexedDB.open('food', 1);
      opening.onupgradeneeded = () => opening.result.createObjectStore('meals', { keyPath: 'key' });
      opening.onsuccess = () => {
        const change = opening.result.transaction('meals', 'readwrite');
        change.objectStore('meals').put({ key: 'probe', state: key });
        change.oncomplete = () => { opening.result.close(); resolve(); };
      };
    });
  }, key);
  assert.deepEqual(await placesOf(key), ['localStorage', 'sessionStorage', 'indexedDB', 'cache']);
  await page.evaluate(async () => {
    localStorage.removeItem('probe');
    sessionStorage.removeItem('probe');
    for (const name of await caches.keys()) await (await caches.open(name)).delete('/probe');
    await new Promise((resolve) => {
      const opening = indexedDB.open('food');
      opening.onsuccess = () => {
        const change = opening.result.transaction('meals', 'readwrite');
        change.objectStore('meals').delete('probe');
        change.oncomplete = () => { opening.result.close(); resolve(); };
      };
    });
  });
});

await test('nothing is copied without a tap', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  const refused = await page.evaluate(() => navigator.clipboard.writeText('x').catch(({ name }) => name));
  assert.equal(refused, 'NotAllowedError', 'the rule of Safari holds in this test');
  const copied = page.evaluate(() => new Promise((resolve) => { document.addEventListener('copy', () => resolve(true)); setTimeout(() => resolve(false), 1500); }));
  await make();
  assert.equal(await copied, false);
  assert.equal(await page.locator('#notice.shown').count(), 0);
  await button('Zkopírovat klíč').click();
  await reads(/Klíč je zkopírovaný\./, '#notice');
});

await test('without HTTPS it is copied the older way, and when that fails it is selected', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  const key = await make();
  await page.evaluate(() => Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined }));
  await button('Zkopírovat klíč').click();
  await reads(/Klíč je zkopírovaný\./, '#notice');
  assert.equal(await pasted(), key);
  await page.evaluate(() => { document.execCommand = () => false; });
  await button('Zkopírovat klíč').click();
  await reads(/Podrž na klíči prst a zvol Kopírovat\./, '#notice');
  assert.equal(await page.evaluate(() => String(getSelection())), key);
});

await test('leaving a key that is not copied asks first', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  const key = await make();
  await link('Zpět').click();
  await page.getByText('Klíč ještě nemáš zkopírovaný').waitFor();
  await dialogButton('Zůstat').click();
  await noDialog();
  assert.equal(await secret.textContent(), key);
  await button('Skrýt').click();
  await dialogButton('Odejít').click();
  await noDialog();
  assert.equal(await secret.count(), 0);
  await link('Zpět').click();
  await page.getByRole('heading', { name: 'Nastavení' }).waitFor();
});

await test('when it was used, and revoking asks first', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  const key = await make();
  await button('Zkopírovat klíč').click();
  // The person goes to the app Shortcuts, runs the shortcut and comes back.
  await setHidden(true);
  assert.equal((await today(key)).ok, true);
  await setHidden(false);
  await reads(/Telefon \| Naposledy použitý dnes /, '.own-keys');
  assert.equal(await secret.textContent(), key, 'what is shown stays');

  await button('Zrušit klíč „Telefon“').click();
  await dialogButton('Nechat').click();
  await noDialog();
  assert.equal((await today(key)).ok, true);
  await button('Zrušit klíč „Telefon“').click();
  await page.getByText('Zkratky s ním hned přestanou fungovat').waitFor();
  await dialogButton('Zrušit klíč').click();
  await reads(/Klíč „Telefon“ je zrušený\./, '#notice');
  assert.equal((await today(key)).code, 'wrong_key');
  assert.equal(await secret.count(), 0, 'a key that does not work is not shown');
  assert.deepEqual(await keys(), []);
  await button('Vytvořit klíč').waitFor();
});

await test('a key revoked elsewhere only disappears', async () => {
  await forgetKeys();
  await api('POST', '/shortcut-keys', { name: 'iPad' });
  await goAnew('/shortcuts');
  await forgetKeys();
  await button('Zrušit klíč „iPad“').click();
  await dialogButton('Zrušit klíč').click();
  await reads(/je zrušený/, '#notice');
  assert.equal(await page.locator('.own-keys li').count(), 0);
});

await test('a lost answer leaves no key that nobody has seen', async () => {
  await forgetKeys();
  await api('POST', '/shortcut-keys', { name: 'Telefon' });
  await goAnew('/shortcuts');
  // Chromium sends it again by itself, a few times.
  network.rule('POST', /shortcut-keys/, 'lose', 100);
  await page.getByText('Další klíč').click();
  assert.equal(await page.getByLabel('Název klíče').inputValue(), 'Telefon 2');
  await button('Vytvořit klíč').click();
  await page.getByText('Server neodpovídá').waitFor();
  assert.ok((await keys()).length > 1, 'the server has made it');
  network.clear();
  await button('Vytvořit klíč').click();
  await secret.waitFor();
  assert.deepEqual((await keys()).map(({ name }) => name), ['Telefon', 'Telefon 2']);
  assert.equal((await today(await secret.textContent())).ok, true);
  await settled();
  assert.equal(await page.locator('.own-keys li').count(), 2);
});

await test('a request that the browser sends twice makes one key, and those of other pages stay', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  // The same name, and this page does not know about it yet.
  await api('POST', '/shortcut-keys', { name: 'Telefon' });
  network.rule('POST', /shortcut-keys/, 'slow', 1, 600);
  const asked = page.waitForRequest((request) => request.method() === 'POST' && request.url().endsWith('/shortcut-keys'));
  await button('Vytvořit klíč').click();
  const wanted = (await asked).postDataJSON();
  await until(async () => assert.equal((await keys()).length, 2));
  // As if the first try had got to the server too.
  const twice = await api('POST', '/shortcut-keys', wanted);
  // At the same time another page shows its key of the same name.
  const other = await api('POST', '/shortcut-keys', { name: 'Telefon', attempt: 'another-page-0001' });
  await secret.waitFor();
  await until(async () => assert.equal((await keys()).length, 3));
  await settled();
  assert.equal(await page.locator('.own-keys li').count(), 3);
  assert.equal((await today(other.secret)).ok, true, 'it stays');
  assert.equal((await today(twice.secret)).ok, false, 'nobody has seen it');
  assert.equal((await today(await secret.textContent())).ok, true);
});

await test('too many keys are refused in the words of the server', async () => {
  await forgetKeys();
  for (let number = 1; number <= 5; number++) await api('POST', '/shortcut-keys', { name: `Telefon ${number}` });
  await goAnew('/shortcuts');
  await page.getByText('Další klíč').click();
  await button('Vytvořit klíč').click();
  await page.getByText('Klíčů může být nejvýš 5.').waitFor();
  assert.equal(await secret.count(), 0);
});

await test('the guide has the address of this server and the steps of docs/zkratky.md', async () => {
  await forgetKeys();
  await goAnew('/shortcuts');
  const folds = page.locator('.folds details');
  assert.deepEqual((await folds.locator('summary').allInnerTexts()).map((title) => title.replace(/\u00a0/g, ' ')),
    ['Jídlo z foťáku nebo ze Sdílet', 'Akční tlačítko', 'Můžu tohle?', 'Váha ze Zdraví', 'Připomínka zapsat jídlo', 'Když to nefunguje']);
  assert.equal(await page.locator('.folds details[open]').count(), 0, 'all folded');
  for (const summary of await folds.locator('summary').all()) await summary.click();
  await button('Zkopírovat adresu').click();
  await reads(/Adresa je zkopírovaná\./, '#notice');
  assert.equal(await pasted(), network.url);

  const doc = fs.readFileSync(path.join(import.meta.dirname, '../../../docs/zkratky.md'), 'utf8');
  const chapter = (number) => doc.split(/^## /m).find((one) => one.startsWith(`${number}. `));
  /** [number, name of the action], from the tables and from "**Krok 19, „…“". */
  const written = (number) => [...chapter(number).matchAll(/^(?:\| (\d+) \| |\*\*Krok (\d+), )(„[^“]+“)/gm)]
    .map(([, row, step, name]) => [Number(row ?? step), name]);
  const shown = (index) => folds.nth(index).evaluate((fold) => [...fold.querySelectorAll('ol')].flatMap((list) =>
    [...list.children].map((step, at) => [list.start + at, step.querySelector('strong').textContent])));
  assert.equal(written(3).length, 22);
  assert.deepEqual(await shown(0), written(3));
  assert.deepEqual(await shown(3), written(5));
  assert.equal(written(6).length, 5);
  assert.deepEqual(await shown(4), written(6));
  const guide = await text('.folds');
  for (const exact of ['/api/quick/meal', '/api/quick/question', '/api/quick/weight', '/api/quick/today', 'Authorization', 'Bearer', 'photo', 'thumb', 'taken', 'kg', 'date', 'message', 'remind']) {
    assert.ok(await page.locator('.guide code').getByText(exact, { exact: true }).count() > 0, exact);
  }
  assert.ok(!/undefined|null|\[object/.test(guide));
});

await test('320 px and 210 %: nothing sticks out', async () => {
  await forgetKeys();
  for (const size of ['106.25%', '210%']) {
    await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (other) => {
      await other.goto(`${network.url}/#/shortcuts`);
      await button(/^Vytvořit klíč/, {}, other).or(other.getByText('Další klíč')).first().waitFor();
      if (await other.getByText('Další klíč').count()) await other.getByText('Další klíč').click();
      await button('Vytvořit klíč', {}, other).click();
      await other.locator('.secret').waitFor();
      for (const summary of await other.locator('.folds summary').all()) await summary.click();
      await settled(other);
      const wide = await other.evaluate(() => [...document.querySelectorAll('main *')]
        .filter((one) => one.getBoundingClientRect().right > innerWidth + 1 || one.scrollWidth > one.clientWidth + 1 && one.tagName === 'BUTTON')
        .map((one) => `${one.tagName}.${one.className}`));
      assert.deepEqual(wide, [], size);
      assert.equal(await other.evaluate(() => document.documentElement.scrollWidth), 320);
    }, (other) => other.route('**/css/app.css', async (route) => {
      const answer = await route.fetch();
      await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', `font-size: ${size}`).replace('font: -apple-system-body;', '') });
    }));
  }
});

await end();
