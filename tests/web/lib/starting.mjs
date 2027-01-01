// For suites about an app that does not start, because a file of it does not come.

import assert from 'node:assert/strict';

import { until } from './time.mjs';

/** Any of the modules without which nothing runs. */
export const MODULE = '/js/words.js';

/** The message stands there after 45 s of silence; a busy machine takes longer. */
const SOON = { timeout: 65_000 };

/** For `network.rewrite`: 5 s are enough, so that the suites do not wait for nothing. */
export const hurried = (path, text) => {
  if (path !== '/js/start-watch.js') return null;
  assert.ok(text.includes('SILENCE_S = 45;'));
  return text.replace('SILENCE_S = 45;', 'SILENCE_S = 5;');
};

/** `world` is what start() returned, with service workers and somebody logged in. */
export async function startStarting({ network, context, newPhone, test }) {
  // The login only: what the app remembers about the person it gets anew.
  const { cookies } = await context.storageState();
  const storageState = { cookies, origins: [] };

  const onPhone = (page) => {
    const title = page.getByRole('heading', { name: 'Nejde to načíst' });
    const app = page.locator('.left');
    let loads = 0;
    page.on('domcontentloaded', () => { loads++; });
    return {
      page,
      loads: () => loads,
      /** Opens the app from nothing. What does not come would hold a usual opening. */
      open: async () => {
        await page.goto('about:blank');
        await page.goto(network.url, { waitUntil: 'commit' });
        loads = 0;
      },
      runs: () => app.waitFor(SOON),
      fails: async () => {
        await title.waitFor(SOON);
        assert.equal(await app.count(), 0);
      },
      retry: () => page.getByRole('button', { name: 'Zkusit znovu' }).click(),
      /** Until the worker has all the files and answers for this page. */
      kept: () => until(async () => assert.ok(await page.evaluate(() => navigator.serviceWorker.controller !== null))),
    };
  };

  /** A test with a phone of its own, which has never seen the app. With `patient` the silence takes as long as it really does. */
  const testNew = (name, body, { patient = false, ...options } = {}) => test(name, async () => {
    network.rewrite = patient ? null : hurried;
    const phone = await newPhone({ storageState, ...options });
    try {
      await body(onPhone(await phone.newPage()));
    } finally {
      network.clear();
      network.rewrite = null;
      await phone.close();
    }
  });
  /** The same with the app already kept in it. */
  const testKept = (name, body) => testNew(name, async (phone) => {
    await phone.open();
    await phone.runs();
    await phone.kept();
    await body(phone);
  });
  return { testNew, testKept };
}
