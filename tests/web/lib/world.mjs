// What every suite starts with: servers of its own, a browser with a phone,
// one person logged in, and short names for what the tests do all the time.

import fs from 'node:fs';
import path from 'node:path';

import { chromium, webkit } from 'playwright-core';

import { drawPhotos } from './photos.mjs';
import { startNetwork } from './network.mjs';
import { startServers } from './servers.mjs';
import { day, sleep, until, zone } from './time.mjs';

export const PASSWORD = 'zkusebni-heslo-1';
export const NAME = 'eva';

/** Products of tools/fake-products.py. */
export const YOGURT = '8590000000015';
export const BISCUITS = '8590000000022';

/** Where the screenshots of failed tests go. */
export const OUTPUT = process.env.FOOD_WEB_OUTPUT ?? path.join(import.meta.dirname, '../output');
export const engine = process.env.FOOD_WEB_BROWSER ?? 'webkit';
const only = process.env.FOOD_WEB_TEST;
/** The iPhone that the app is made for. */
const PHONE = { viewport: { width: 402, height: 874 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true, locale: 'cs-CZ', timezoneId: zone };
/** What a browser says about requests that the tests themselves break or let be refused. */
const EXPECTED = /Failed to load|Could not connect|network connection|ERR_|access control|apply a stylesheet|inline style|due to access control|Load failed|^\s*\/127\.0\.0\.1:\d+\/\S*\.\s*$/;

let count = 0;
/** A new key of a request. */
export const newKey = () => `00000000-0000-4000-8000-${String(Date.now() + count++).padStart(12, '0')}`;
export const item = (name, grams, kcal, protein, carbs, fat, fat_high = fat, fiber = 1) => ({ name, grams, kcal, protein, carbs, fat, fat_high, fiber });

/**
 * Options:
 *   analysisDelay   seconds before the fake Claude answers
 *   dailyAnalyses   how many estimates one person may have in a day
 *   productsAreOn   false switches Open Food Facts off in the app
 *   serviceWorkers  'allow' for suites in which the service worker matters
 *   phone, launch   more options of the browser's context and of the browser
 *   prepare         called with the context before the first page
 *   isLoggedIn      false: the account exists, but the page is not opened
 *   google          what stands in for Google, see google.mjs; without it nobody logs in by it
 *   beforeEach      called before every test; 'startOver' for tests that share nothing
 */
export async function start({
  analysisDelay = 0.3, dailyAnalyses, productsAreOn = true, serviceWorkers = 'block', phone = {}, launch = {}, prepare, isLoggedIn = true, google = null, beforeEach,
} = {}) {
  const servers = await startServers({ analysisDelay, dailyAnalyses, productsAreOn, google });
  const network = await startNetwork(servers.port);
  const browser = await { chromium, webkit }[engine].launch(launch);
  const errors = [];

  /** Another phone; `storageState` of the first one makes it the same person. */
  const newPhone = async (options = {}) => {
    const phone = await browser.newContext({ ...PHONE, serviceWorkers, ...options });
    const note = (error) => { if (!EXPECTED.test(error)) errors.push(error); };
    phone.on('weberror', (found) => note(`${found.error().message}\n${found.error().stack ?? ''}`));
    phone.on('console', (message) => { if (message.type() === 'error') note(message.text()); });
    return phone;
  };
  const context = await newPhone(phone);
  await prepare?.(context);
  const page = await context.newPage();

  // --- the app past the bad network ---------------------------------------
  const address = `http://127.0.0.1:${servers.port}/api`;
  const api = async (method, where, data, from = context) => {
    const answer = await from.request.fetch(address + where, { method, data });
    if (!answer.ok()) throw new Error(`${method} ${where}: ${answer.status()} ${await answer.text()}`);
    return answer.status() === 204 ? null : answer.json();
  };
  const upload = async (where, meta, pictures = []) => {
    const head = Buffer.from(JSON.stringify({ key: newKey(), ...meta }));
    const answer = await context.request.post(`${address}${where}?meta=${head.length}&thumb=${pictures[0]?.length ?? 0}`, {
      data: Buffer.concat([head, ...pictures]), headers: { 'content-type': 'application/octet-stream' },
    });
    if (!answer.ok()) throw new Error(`${where}: ${answer.status()} ${await answer.text()}`);
    return answer.json();
  };
  const entries = async (when = 0) => (await api('GET', `/days/${typeof when === 'string' ? when : day(when)}`)).entries;
  const troubles = async (offset = 0) => (await api('GET', `/days/${day(offset)}`)).troubles;
  const questions = () => api('GET', '/queries');
  /** A meal with known values; `flags` null: nobody said what is in it. */
  const addEntry = (offset, time, meal, title, items, flags = []) =>
    api('POST', '/entries', { key: newKey(), date: day(offset), time, meal, title, items, ...(flags && { flags }) });
  /** Changes only the given parts of the profile. */
  const changeProfile = async (change) => {
    const { revision, profile } = await api('GET', '/profile');
    return api('PUT', '/profile', { revision, profile: { ...profile, ...change } });
  };
  /** One item with this much fat, eaten today in the first minute unless `more` says otherwise. */
  const addMeal = (title, fat, meal = 'lunch', more = {}) => api('POST', '/entries', {
    key: newKey(), date: day(), time: '00:01', meal, title, items: [item('jídlo', 300, 400, 20, 30, fat)], ...more,
  });
  const { photo, asJpeg } = drawPhotos(context);
  /** A meal estimated from a photo (`hue`) or a note; with `items` corrected to them. */
  const addPhotoEntry = async ({ hue, title = '', note = hue === undefined ? title : '', date = day(), time, meal, items, flags = [] }) => {
    const pictures = hue === undefined ? [] : [await photo({ width: 240, height: 240, hue }), await photo({ hue })].map(({ buffer }) => buffer);
    const entry = await upload('/entries/analyse', { note, date, time, meal }, pictures);
    if (!items) return entry;
    return api('PUT', `/entries/${entry.id}`, { revision: entry.revision, date: entry.date, time: entry.time, meal: entry.meal, title, flags, items });
  };
  /** Until the analysis of the entry has ended, one way or the other. */
  const analysed = (id) => until(async () => {
    const entry = await api('GET', `/entries/${id}`);
    if (['pending', 'running'].includes(entry.analysis?.state)) throw new Error(`entry ${id} is still being analysed`);
    return entry;
  });
  const addQuestion = (note) => upload('/queries', { note });
  /** Until the question has its answer. */
  const answered = (id) => until(async () => {
    const question = await api('GET', `/queries/${id}`);
    if (['pending', 'running'].includes(question.analysis?.state)) throw new Error(`question ${id} is still being answered`);
    return question;
  });
  /** Asks about different dishes until the answer has only one, and such as is wanted. */
  const askedAbout = async (isWanted) => {
    for (let length = 1; length <= 30; length++) {
      const question = await answered((await addQuestion('x'.repeat(length))).id);
      if (question.dishes.length === 1 && isWanted(question.dishes[0])) return question;
    }
    throw new Error(`no such dish: ${isWanted}`);
  };
  /** Deletes the meals of the last days, all questions, own foods and own meals. */
  const wipe = async () => {
    for (let offset = -9; offset <= 1; offset++) {
      const { entries, troubles } = await api('GET', `/days/${day(offset)}`);
      for (const { id } of entries) await api('DELETE', `/entries/${id}`);
      for (const { id } of troubles) await api('DELETE', `/troubles/${id}`);
    }
    for (const kind of ['/foods', '/meals', '/drafts']) for (const { id } of await api('GET', kind)) await api('DELETE', `${kind}/${id}`);
    for (let found; (found = await questions()).length;) for (const { id } of found) await api('DELETE', `/queries/${id}`);
  };

  // --- the page -----------------------------------------------------------
  /** Until the page has asked for all it wants, has drawn it and nothing slides any more. */
  const settled = async (where = page) => {
    await network.quiet();
    await where.evaluate(async () => {
      await new Promise((resolve) => { requestAnimationFrame(() => setTimeout(resolve)); });
      const ending = document.getAnimations().filter((animation) => animation.effect.getComputedTiming().endTime !== Infinity);
      await Promise.race([
        Promise.allSettled(ending.map(({ finished }) => finished)),
        new Promise((resolve) => { setTimeout(resolve, 1000); }),
      ]);
    });
  };
  /** Opens an address of the app anew, also when it is the present one. */
  const go = async (hash, where = page) => {
    const address = `${network.url}/#${hash}`;
    if (where.url() === address) {
      await where.goto(`${network.url}/#/x`);
      // A form goes one step back in the history to be left. It must not meet the next step.
      await settled(where);
    }
    await where.goto(address);
    await settled(where);
    // WebKit may load the page anew and so hide it, Chromium stays with the question.
    if (await where.getByRole('dialog', { name: 'Odejít bez uložení?' }).count() > 0) throw new Error(`something was left unsaved before ${hash}`);
  };
  /** The screen as after a start: only a new page forgets what was typed. */
  const goAnew = async (hash) => {
    await page.goto('about:blank');
    await go(hash);
  };
  /**
   * Taps what ends the screen, and waits until the app has left it. It leaves
   * only after the answer of the server: a test that saw the entry there and
   * went on sooner would be taken from where it went.
   */
  const leaveBy = async (locator) => {
    // "Odejít" stands there once the form has its address back: read sooner, it is the one that it is left for.
    await locator.waitFor();
    const before = page.url();
    await locator.click();
    await page.waitForURL((url) => url.href !== before);
  };
  /** The app opened from nothing, on today. */
  const fresh = async (where = page) => {
    await where.goto('about:blank');
    await where.goto(`${network.url}/#/`);
    await where.locator('.left').waitFor();
    await settled(where);
  };
  /**
   * Goes from whatever the test before has left on the page to an address
   * without the app. A page that is just going somewhere itself cancels that,
   * or WebKit never says that it is there; only then it is tried again. Opening
   * the app is never repeated, so nothing that is wrong with it is hidden.
   */
  const leaveFor = async (address) => {
    for (let tries = 1; ; tries++) {
      try {
        await page.goto(address, { timeout: 10_000 });
        return;
      } catch (error) {
        if (tries === 3 || !/Load request cancelled|interrupted by another navigation|Timeout \d+ms exceeded/.test(error.message)) throw error;
        // Its own way has to end, else the next try is in the way of this one.
        await sleep(200);
      }
    }
  };
  /** Nothing in the diary, nothing in the phone, today is shown. */
  const startOver = async () => {
    await leaveFor('about:blank');
    // Of the app, but without its page, so that nothing is written meanwhile.
    await leaveFor(`${network.url}/api/session`);
    await page.evaluate(async () => {
      localStorage.clear();
      sessionStorage.clear();
      if (!(await indexedDB.databases()).length) return;
      await new Promise((resolve, reject) => {
        const opening = indexedDB.open('food');
        opening.onerror = reject;
        opening.onsuccess = () => {
          const database = opening.result;
          const change = database.transaction('meals', 'readwrite');
          change.objectStore('meals').clear();
          change.oncomplete = () => { database.close(); resolve(); };
          change.onabort = reject;
        };
      });
    });
    await wipe();
    await fresh();
  };
  const button = (name, options, where = page) => where.getByRole('button', { name, ...options });
  const link = (name, where = page) => where.getByRole('link', { name });
  /** What can be read there, lines divided by " | ". */
  const text = async (selector = '#screen', where = page) =>
    (await where.locator(selector).first().innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
  /** Until the place has a text like that. */
  const reads = (pattern, selector = '#screen', ms = 15_000) => until(async () => {
    const found = await text(selector);
    if (!pattern.test(found)) throw new Error(`no ${pattern} in: ${found}`);
  }, ms);
  const isGone = (locator) => locator.waitFor({ state: 'detached' });
  const dialogButton = (name, where = page) => where.locator('dialog').last().getByRole('button', { name, exact: true });
  const noDialog = (where = page) => until(async () => {
    const [found] = await where.locator('dialog').allInnerTexts();
    if (found !== undefined) throw new Error(`there is a dialog: ${found}`);
  });
  /** The browser says that the signal is back. */
  const online = (where = page) => where.evaluate(() => dispatchEvent(new Event('online')));
  /** The app goes to the background or comes back. */
  const setHidden = (isHidden, where = page) => where.evaluate((isHidden) => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => isHidden });
    document.dispatchEvent(new Event('visibilitychange'));
  }, isHidden);
  /** Gives a file to the button that opens the camera or the gallery. */
  const choosePhoto = async (file, opener = 'Vyfotit', where = page) => {
    const [chooser] = await Promise.all([
      where.waitForEvent('filechooser'),
      (typeof opener === 'string' ? button(opener, {}, where) : opener).click(),
    ]);
    await chooser.setFiles(file);
  };
  /** Picks a file for a new meal from the gallery. */
  const pickPhoto = async (file, where = page) => {
    await button('Jinak', {}, where).click();
    await choosePhoto(file, where.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }), where);
  };
  /** A photo, until its form shows it: from the gallery, as a meal from the camera has no form, or by another `opener`. */
  const takePhoto = async (opener = null, file = undefined, where = page) => {
    const chosen = file ?? await photo();
    await (opener ? choosePhoto(chosen, opener, where) : pickPhoto(chosen, where));
    await where.locator('.capture-photo img').waitFor();
  };
  /** Types the digits of a barcode, from today. Returns the address of the product. */
  const typeCode = async (code, where = page) => {
    await go('/', where);
    await button('Jinak', {}, where).click();
    await button('Čárový kód', {}, where).click();
    await where.getByLabel('Čísla pod kódem').fill(code);
    await button('Najít', {}, where).click();
    await where.waitForURL(/#\/kod\//);
    return where.url().split('#')[1];
  };
  /** The same, until the product and its verdict are there. */
  const openProduct = async (code, where = page) => {
    await typeCode(code, where);
    await where.locator('.advice').waitFor();
    await settled(where);
  };
  /** Opens the form of a meal ('Nové jídlo') or of a question ('Můžu tohle?') for words. */
  const openWords = async (group, note, where = page) => {
    await button('Jinak', {}, where).click();
    await where.getByRole('group', { name: group }).getByRole('button', { name: 'Napsat' }).click();
    if (note !== undefined) await where.locator('#note').fill(note);
  };
  /**
   * Asks "Můžu tohle?" by words from the shown day; without waiting only until it is
   * sent. Returns the address of the answer.
   */
  const ask = async (note, { isAwaited = true, where = page } = {}) => {
    await openWords('Můžu tohle?', note, where);
    await button('Zjistit', { exact: true }, where).click();
    await where.waitForURL(/dotaz\//);
    if (isAwaited) {
      await where.locator('.advice, .dishes, .answer-energy').first().waitFor();
      await settled(where);
    }
    return where.url().split('#')[1];
  };
  /** Writes the asked dish as eaten. */
  const eat = async (portion, where = page) => {
    await button('Dám si tohle', {}, where).first().click();
    await dialogButton(portion, where).click();
  };
  /** The buttons of the form of a new meal or question. */
  const formButton = (name) => page.locator('.capture').getByRole('button', { name });
  /** Throws the filled form away. */
  const throwAway = async () => {
    await formButton('Zrušit').click();
    await dialogButton('Zahodit').click();
    await noDialog();
  };
  /** Opens a meal of today, until also its last part is there. */
  const openEntry = async (id) => {
    await go(`/zaznam/${day()}/${id}`);
    await page.getByRole('heading', { name: 'Příště bez focení' }).waitFor();
  };
  const backToDay = async (where = page) => {
    await link(/^Zpět/, where).click();
    await where.locator('.left').waitFor();
  };
  /** Another phone, on which the same person logs in; `prepare` gets its page before it opens the app. */
  const onAnotherPhone = async (options, body, prepare) => {
    const phone = await newPhone(options);
    try {
      const other = await phone.newPage();
      await prepare?.(other);
      await other.goto(network.url);
      await logIn(NAME, other);
      await other.locator('.left').waitFor();
      await body(other);
    } finally {
      await phone.close();
    }
  };
  const logIn = async (name = NAME, where = page) => {
    await where.getByLabel('Jméno').waitFor();
    // The page may still be asking who is logged in, and draws the form anew then.
    await settled(where);
    await where.getByLabel('Jméno').fill(name);
    await where.getByLabel('Heslo').fill(PASSWORD);
    await button('Přihlásit', { exact: true }, where).click();
  };
  /** The first login of a new person: the question about the diet, then today. */
  const logInFirstTime = async (name, where = page) => {
    await logIn(name, where);
    await where.getByText('Hlídat tuk?').waitFor();
    await button('Pokračovat', {}, where).click();
    await where.locator('.left').waitFor();
  };
  const logOut = async (where = page) => {
    await go('/nastaveni', where);
    await button('Odhlásit', { exact: true }, where).click();
    await where.locator('dialog, #username').first().waitFor();
    if (await where.locator('dialog').count()) await dialogButton('Odhlásit', where).click();
    await where.locator('#username').waitFor();
  };

  // --- the tests ----------------------------------------------------------
  let failed = 0;
  const test = async (name, body) => {
    if (only && !name.includes(only)) return;
    const from = Date.now();
    network.clear();
    try {
      if (beforeEach === 'startOver') await startOver();
      else await beforeEach?.();
      network.seen = [];
      await body();
      console.log(`ok    ${name} (${Date.now() - from} ms)`);
    } catch (error) {
      failed++;
      const file = path.join(OUTPUT, `${path.basename(process.argv[1], '.mjs')}-${engine}-${failed}.png`);
      fs.mkdirSync(OUTPUT, { recursive: true });
      await page.screenshot({ path: file, timeout: 5000 }).catch(() => {});
      console.log(`FAIL  ${name} (${Date.now() - from} ms)`);
      console.log(String(error.stack ?? error).split('\n').slice(0, 14).join('\n').replace(/^/gm, '      '));
      if (network.unanswered.length) console.log(`      not answered by the app: ${network.unanswered.slice(-5).join(', ')}`);
      console.log(`      requests: ${network.seen.slice(-12).join(', ')}\n      screenshot: ${file}`);
    }
    network.clear();
    await context.setOffline(false);
  };
  const end = async () => {
    if (errors.length) {
      failed++;
      console.log(`FAIL  errors of the page\n${[...new Set(errors)].slice(0, 10).map((error) => error.slice(0, 600)).join('\n').replace(/^/gm, '      ')}`);
    }
    if (failed) console.log(`      log of the app:\n${servers.log().split('\n').slice(-20).join('\n').replace(/^/gm, '      ')}`);
    await browser.close();
    network.close();
    await servers.stop();
    if (failed) process.exitCode = 1;
  };

  await api('POST', '/setup', { code: servers.setupCode, name: NAME, password: PASSWORD });
  await changeProfile({ diet: { enabled: true, limits: { meal: 15, day: 50 } } });
  if (isLoggedIn) await fresh();

  return {
    browser, context, page, network, servers, newPhone, test, end, log: servers.log,
    api, entries, troubles, questions, addEntry, addMeal, addPhotoEntry, analysed, addQuestion, answered, askedAbout, changeProfile, wipe, photo, asJpeg,
    settled, go, goAnew, leaveBy, fresh, startOver, button, link, dialogButton, text, reads, isGone, noDialog, online, setHidden,
    choosePhoto, takePhoto, pickPhoto, typeCode, openProduct, openWords, ask, eat,
    formButton, throwAway, openEntry, backToDay, onAnotherPhone, logIn, logInFirstTime, logOut,
  };
}
