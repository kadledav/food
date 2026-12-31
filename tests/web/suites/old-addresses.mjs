// The addresses of the pages were Czech at first. People have them on the home
// screen, in Shortcuts and among bookmarks, so each has to open its page for good.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

import { ROUTES } from '../../../web/js/routes.js';
import { day, until } from '../lib/time.mjs';
import { item, newKey, start, YOGURT } from '../lib/world.mjs';

const WEB = path.join(import.meta.dirname, '../../../web/js');

const { page, context, network, test, end, api, addEntry, newPhone, settled, go, fresh, text, button, typeCode, addQuestion, answered, logIn, logOut, dialogButton } = await start({
  serviceWorkers: 'allow',
  // Which addresses the page has given itself: one may lead at once somewhere else.
  prepare: (phone) => phone.addInitScript(() => {
    window.given = [];
    const replace = history.replaceState.bind(history);
    history.replaceState = (state, title, address) => { window.given.push(address); replace(state, title, address); };
  }),
});

const entry = await addEntry(0, '08:00', 'breakfast', 'Kaše', [item('kaše', 300, 300, 10, 50, 5)]);
const meal = await api('POST', '/meals', { key: newKey(), title: 'Guláš', portions: 4, items: [item('guláš', 1200, 1600, 120, 80, 60)] });
const food = await api('POST', '/foods', { name: 'Šunka 50 % sójová', per_100: { kcal: 110, protein: 20, carbs: 1, fat: 3 } });
const question = await answered((await addQuestion('jablko')).id);
await fresh();
const scan = (await typeCode(YOGURT)).split('/').at(-1);
const today = day();
const name = encodeURIComponent(food.name);
/** Of something that is no longer in the phone. */
const KEY = '00000000-0000-4000-8000-00000000abcd';

/** Written down here once more, so that nothing can be taken out of the app unnoticed. */
const ADDRESSES = [
  [`den/${today}`, `day/${today}`],
  [`den/${day(-1)}`, `day/${day(-1)}`],
  [`zaznam/${today}/${entry.id}`, `entries/${today}/${entry.id}`],
  [`zaznam/${today}/${entry.id}/upravit`, `entries/${today}/${entry.id}/edit`],
  [`novy/${today}`, `new-entry/${today}`],
  [`novy/${today}/own/${name}`, `new-entry/${today}/own/${name}`],
  [`novy/${today}/eaten/ka%C5%A1e`, `new-entry/${today}/eaten/ka%C5%A1e`],
  [`novy/${today}/basic/Rohl%C3%ADk`, `new-entry/${today}/basic/Rohl%C3%ADk`],
  [`oprava/${KEY}`, `fix/${KEY}`],
  ['znovu', 'again'],
  [`znovu/${day(-1)}`, `again/${day(-1)}`],
  [`znovu/${today}/hledat`, `again/${today}/search`],
  [`znovu/${today}/hledat/kaše znovu`, `again/${today}/search/kaše znovu`],
  ['co-si-dat', 'suggestions'],
  ['co-si-dat/dinner', 'suggestions/dinner'],
  [`moje/${meal.id}`, `meals/${meal.id}`],
  [`moje/${meal.id}/kolik`, `meals/${meal.id}/portion`],
  [`moje/${meal.id}/kolik/${day(-1)}`, `meals/${meal.id}/portion/${day(-1)}`],
  [`moje/${meal.id}/kolik/novy`, `meals/${meal.id}/portion/new`],
  [`moje/${meal.id}/kolik/co-si-dat`, `meals/${meal.id}/portion/suggestions`],
  [`moje/${meal.id}/kolik/dnes`, `meals/${meal.id}/portion/today`],
  ['recept/novy', 'recipes/new'],
  [`recept/${KEY}`, `recipes/${KEY}`],
  ['potraviny', 'foods'],
  ['potraviny/nova', 'foods/new'],
  [`potraviny/${food.id}`, `foods/${food.id}`],
  [`dotaz/${question.id}`, `questions/${question.id}`],
  ['dotazy', 'questions'],
  [`kod/${scan}`, `scan/${scan}`],
  [`kod/${scan}/obal`, `scan/${scan}/package`],
  [`obal/${KEY}`, `package/${KEY}`],
  ['fotky', 'photos'],
  ['prehled', 'overview'],
  ['prehled/vaha', 'overview/weight'],
  ['pro-lekare', 'report'],
  ['cil', 'goal'],
  ['ucty', 'accounts'],
  ['ucty/1', 'accounts/1'],
  ['napoveda', 'help'],
  ['spotreba', 'spending'],
  ['zkratky', 'shortcuts'],
  ['cteni', 'reading-keys'],
  ['druhy-krok', 'second-step'],
  ['nastaveni', 'settings'],
  ['nastaveni/heslo', 'settings/password'],
];

const hash = (where = page) => decodeURI(new URL(where.url()).hash).slice(2);
/** Until this address is shown, and its page. */
const arrives = async (address, where = page) => {
  await until(async () => assert.equal(hash(where), decodeURI(address)));
  await settled(where);
};
const heading = (where = page) => where.locator('#screen h1').first().innerText();
/** What is half written would open instead of today; the scanned code has to stay. From a page without the app, so that nothing is written meanwhile. */
const dropDrafts = async () => {
  await page.goto(`${network.url}/api/session`);
  await page.evaluate(() => new Promise((resolve, reject) => {
    localStorage.removeItem('food.leaving');
    const opening = indexedDB.open('food');
    opening.onerror = reject;
    opening.onsuccess = () => {
      const change = opening.result.transaction('meals', 'readwrite');
      const store = change.objectStore('meals');
      store.getAll().onsuccess = ({ target }) => { for (const { key, state } of target.result) if (state === 'draft') store.delete(key); };
      change.oncomplete = () => { opening.result.close(); resolve(); };
      change.onabort = reject;
    };
  }));
};
/** What an address opens from nothing: the page, where it stays, and what the address was at first. */
const opened = async (address) => {
  await dropDrafts();
  await page.goto(`${network.url}/#/${address}`);
  await page.locator('#screen h1').first().waitFor();
  await settled();
  return { title: await heading(), fields: await page.locator('#screen input').count(), stays: hash(), given: await page.evaluate(() => window.given[0] ?? null) };
};

await test('every old address opens its page with all that it says, under the present address', async () => {
  for (const [old, present] of ADDRESSES) {
    const wanted = await opened(present);
    const found = await opened(old);
    assert.equal(decodeURI(found.given ?? ''), `#/${decodeURI(present)}`, old);
    assert.deepEqual({ ...found, given: null }, { ...wanted, given: null }, old);
    // What is not in the phone leads on to somewhere else, the others stay.
    // The first food of a new meal goes out of the address, so that it is not put in twice.
    if (!old.includes(KEY)) assert.equal(found.stays, decodeURI(present).replace(/^(new-entry\/[\d-]+)\/.*/, '$1'), old);
  }
});

await test('there is no route without an old address, only Google had this one always', async () => {
  const known = Object.entries(ROUTES).filter(([, pattern]) => !ADDRESSES.some(([, present]) => pattern.test(present))).map(([route]) => route);
  assert.deepEqual(known, ['google']);
  // And nothing old is a route.
  assert.deepEqual(ADDRESSES.filter(([old]) => Object.values(ROUTES).some((pattern) => pattern.test(old))), []);
});

await test('the parameters arrive', async () => {
  await opened(`novy/${today}/own/${name}`);
  assert.match(await page.locator('#screen').evaluate((screen) => [...screen.querySelectorAll('input')].map(({ value }) => value).join('|')), /Šunka 50 % sójová/);
  await opened(`znovu/${today}/hledat/guláš`);
  assert.equal(await page.getByRole('searchbox').inputValue(), 'guláš');
  await opened(`zaznam/${today}/${entry.id}`);
  assert.match(await text(), /Kaše/);
  await dropDrafts();
});

await test('no extra step in the history: the way back leads to where one was, and forth to the present address', async () => {
  // A window of its own: a browser remembers only so many steps, and the first one has made them all.
  const other = await context.newPage();
  await fresh(other);
  const steps = await other.evaluate(() => history.length);
  await other.evaluate(() => { location.hash = '#/nastaveni'; });
  await arrives('settings', other);
  assert.equal(await other.evaluate(() => history.length), steps + 1);
  await other.evaluate(() => { location.hash = '#/napoveda'; });
  await arrives('help', other);
  await other.goBack();
  await arrives('settings', other);
  await other.getByRole('heading', { name: 'Nastavení', exact: true }).waitFor();
  await other.goBack();
  await arrives('', other);
  await other.locator('.left').waitFor();
  await other.goForward();
  await arrives('settings', other);
  await other.close();
});

await test('an unknown address shows today and stays as it is', async () => {
  for (const unknown of ['x', 'nastaveni/neco', 'zaznam', 'potraviny/stara', 'prehled/vaha/x', `novy/${today}/jine/x`, 'nastaveni-x', 'toString']) {
    const { stays } = await opened(unknown);
    assert.equal(stays, unknown);
    assert.equal(await page.locator('.left').count(), 1, unknown);
  }
});

await test('what is half written is asked about before an old address opens', async () => {
  await go('/goal');
  await page.getByText('Přibrat').click();
  await page.evaluate(() => { location.hash = '#/prehled'; });
  await dialogButton('Zůstat').click();
  assert.equal(hash(), 'goal');
  assert.ok(await page.getByLabel('Přibrat').isChecked());
  // The old address of the same page asks for nothing and loses nothing.
  await page.evaluate(() => { location.hash = '#/cil'; });
  await arrives('goal');
  assert.equal(await page.locator('dialog').count(), 0);
  assert.ok(await page.getByLabel('Přibrat').isChecked());
  await page.evaluate(() => { location.hash = '#/prehled'; });
  await dialogButton('Odejít').click();
  await arrives('overview');
});

await test('without a signal', async () => {
  await fresh();
  await page.evaluate(() => navigator.serviceWorker.ready);
  await until(async () => assert.ok(await page.evaluate(() => navigator.serviceWorker.controller !== null)));
  await go('/settings');
  await go('/help');
  await context.setOffline(true);
  network.down = true;
  await page.evaluate(() => { location.hash = '#/potraviny/nova'; });
  await arrives('foods/new');
  await page.getByRole('heading', { name: 'Nová potravina' }).waitFor();
  await page.evaluate(() => { location.hash = '#/napoveda'; });
  await arrives('help');
  // Also right after the opening.
  await page.evaluate(() => { history.replaceState(null, '', '#/napoveda'); });
  await page.reload();
  await page.getByRole('heading', { name: 'Začni tady' }).waitFor();
  assert.equal(hash(), 'help');
});

await test('an old address opened before the login waits for it', async () => {
  await logOut();
  await page.goto('about:blank');
  await page.goto(`${network.url}/#/potraviny`);
  await logIn();
  await arrives('foods');
  assert.match(await text(), /Šunka 50 % sójová/);
});

await test('the way back from Google to a screen that an older version has noted', async () => {
  await go('/settings');
  await page.evaluate(() => sessionStorage.setItem('food.back', '#/ucty'));
  await page.goto(`${network.url}/google?error=access_denied`);
  await arrives('accounts');
  await page.getByRole('heading', { name: 'Účty', exact: true }).waitFor();
});

await test('a phone that still has the pages of the old version', async () => {
  // They know only the old address of the settings.
  let isOld = true;
  network.rewrite = (file, code) => {
    if (file === '/sw.js') return isOld ? code.replace(/VERSION = '...../, "VERSION = '00000") : null;
    if (file !== '/js/routes.js' || !isOld) return null;
    return code.replace('settings: /^settings(?:\\/(password))?$/', 'settings: /^nastaveni(?:\\/(heslo))?$/').replace('.find(([pattern]) => pattern.test(where))', '.find(() => false)');
  };
  const phone = await newPhone({ storageState: await context.storageState() });
  try {
    const other = await phone.newPage();
    await other.goto(network.url);
    await other.locator('.left').waitFor();
    await until(async () => assert.ok(await other.evaluate(() => navigator.serviceWorker.controller !== null)));
    await other.goto(`${network.url}/#/nastaveni`);
    await other.getByRole('heading', { name: 'Nastavení', exact: true }).waitFor();
    assert.equal(hash(other), 'nastaveni');
    // The new pages come while the old address is open: the same place under the new one.
    isOld = false;
    await until(async () => {
      await other.reload();
      await until(async () => assert.equal(hash(other), 'settings'), 2000);
    }, 30_000);
    await other.getByRole('heading', { name: 'Nastavení', exact: true }).waitFor();
  } finally {
    network.rewrite = null;
    await phone.close();
  }
});

await test('a new address in the pages of the old version: today, and its page as soon as the new ones are there', async () => {
  let isOld = true;
  network.rewrite = (file, code) => {
    if (file === '/sw.js') return isOld ? code.replace(/VERSION = '...../, "VERSION = '00000") : null;
    return file === '/js/routes.js' && isOld ? code.replace('settings: /^settings', 'settings: /^nastaveni') : null;
  };
  const phone = await newPhone({ storageState: await context.storageState() });
  try {
    const other = await phone.newPage();
    await other.goto(network.url);
    await other.locator('.left').waitFor();
    await until(async () => assert.ok(await other.evaluate(() => navigator.serviceWorker.controller !== null)));
    await other.goto(`${network.url}/#/settings`);
    await other.locator('.left').waitFor();
    isOld = false;
    await until(async () => {
      await other.reload();
      await other.getByRole('heading', { name: 'Nastavení', exact: true }).waitFor({ timeout: 2000 });
    }, 30_000);
    await other.getByRole('heading', { name: 'Nastavení', exact: true }).waitFor();
    assert.equal(hash(other), 'settings');
  } finally {
    network.rewrite = null;
    await phone.close();
  }
});

await test('the video of the help is there also under its old address', async () => {
  for (const kind of ['mp4', 'jpg', 'vtt']) {
    const [old, present] = await Promise.all(['napoveda', 'help'].map((one) => context.request.get(`${network.url}/video/${one}.${kind}`)));
    assert.equal(old.status(), present.status(), kind);
    assert.equal(old.headers()['content-type'], present.headers()['content-type'], kind);
    assert.ok((await old.body()).equals(await present.body()), kind);
  }
});

await test('every link in the pages leads to a page', async () => {
  const files = fs.readdirSync(WEB, { recursive: true }).filter((file) => file.endsWith('.js'));
  const firsts = new Set(['', ...Object.values(ROUTES).map((pattern) => /^\^([a-z-]+)/.exec(pattern.source)[1])]);
  const links = files.flatMap((file) => [...fs.readFileSync(path.join(WEB, file), 'utf8').matchAll(/#\/([^'"`\s)]*)/g)].map(([, address]) => ({ file, address })));
  assert.ok(links.length > 100, `${links.length} links`);
  // What an address is put together from is not known here, only how it begins.
  const isKnown = (address) => (address.includes('$') ? firsts.has(address.split(/[/$]/)[0]) : address === '' || Object.values(ROUTES).some((pattern) => pattern.test(address)));
  assert.deepEqual(links.filter(({ address }) => !isKnown(address.replace(/^\$\{.*/, ''))), []);
});

await end();
