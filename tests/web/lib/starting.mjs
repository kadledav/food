// For suites about an app that does not start, because a file of it does not come.

import assert from 'node:assert/strict';

import { until } from './time.mjs';

/** Any of the modules without which nothing runs. */
export const MODULE = '/js/words.js';
/** The phone loses these files of the app, or all of them, and keeps the worker. */
export const lose = (page, addresses = null) => page.evaluate(async (addresses) => {
  for (const name of await caches.keys()) {
    if (!addresses) await caches.delete(name);
    else for (const address of addresses) await (await caches.open(name)).delete(address);
  }
}, addresses);

/** The message stands there after 6 s of silence, at a first visit after 10 s; a busy machine takes longer. */
const SOON = { timeout: 20_000 };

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

  /** A test with a phone of its own, which has never seen the app. */
  const testNew = (name, body, options = {}) => test(name, async () => {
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
