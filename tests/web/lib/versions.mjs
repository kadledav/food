// Pretends that the server has got a newer version of the app.

import assert from 'node:assert/strict';

import { until } from './time.mjs';

/**
 * For suites about new versions; `world` is what start() returned. Every test
 * gets a phone that has just been loaded with the present version, and its
 * `page`, `name()` (the heading, which says the version) and `loads()` (how
 * many times the page has been loaded since).
 */
export async function startVersions({ network, context, newPhone, test, settled }) {
  const versions = {
    number: 0,
    /** Every answer is a version newer than the last one. */
    isAlwaysNew: false,
    /** For how long the new version is being downloaded. */
    delay: 0,
    title: () => `Verze ${versions.number}`,
    /** Loads the page while a new version is there that takes a moment to download. */
    async publish(page) {
      versions.number++;
      versions.delay = 1500;
      await page.reload();
      await page.locator('.left').waitFor();
    },
  };
  network.rewrite = async (path, text) => {
    if (path === '/sw.js') {
      if (versions.isAlwaysNew) versions.number++;
      return text.replace(/VERSION = '...../, `VERSION = '${String(versions.number).padStart(5, '0')}`);
    }
    if (path !== '/js/format.js') return null;
    if (versions.delay) await new Promise((resolve) => { setTimeout(resolve, versions.delay); });
    return text.replace("return 'Dnes'", `return '${versions.title()}'`);
  };

  const storageState = await context.storageState();
  const testVersion = (title, body) => test(title, async () => {
    const phone = await newPhone({ storageState });
    try {
      const page = await phone.newPage();
      const name = async () => (await page.locator('h1').first().innerText()).split('\n')[0];
      let loads = 0;
      // The app may be seen a moment before the load event.
      page.on('domcontentloaded', () => { loads++; });
      versions.number++;
      await page.goto(network.url);
      await page.locator('.left').waitFor();
      await until(async () => assert.ok(await page.evaluate(() => navigator.serviceWorker.controller !== null)));
      await settled(page);
      assert.equal(await name(), versions.title());
      loads = 0;
      await body({ page, name, loads: () => loads });
    } finally {
      versions.isAlwaysNew = false;
      versions.delay = 0;
      await phone.close();
    }
  });
  return { versions, testVersion };
}

/** The app goes away, and so many minutes pass meanwhile. */
export const hide = (page, minutes = 0) => page.evaluate((minutes) => {
  Object.defineProperty(document, 'hidden', { value: true, configurable: true });
  document.dispatchEvent(new Event('visibilitychange'));
  if (!minutes) return;
  const { now } = Date;
  Date.now = () => now() + minutes * 60_000;
}, minutes);

export const show = (page) => page.evaluate(() => {
  Object.defineProperty(document, 'hidden', { value: false, configurable: true });
  document.dispatchEvent(new Event('visibilitychange'));
});

/** Until the line about the new version is there. */
export const line = (page) => page.getByText('Je tu nová verze').waitFor();

/** The app remembers when it loaded a version by itself, not to do it again soon. This forgets it. */
export const forgetLoading = (page) => page.evaluate(() => sessionStorage.removeItem('version-loaded'));
