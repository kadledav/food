// The words of the suites about the weight.

import assert from 'node:assert/strict';

import { day, until } from './time.mjs';

export function weighing({ page, api, button, dialogButton }) {
  /** What the server has for the day. */
  const kgs = async (offset = 0) => (await api('GET', `/weights?from=${day(offset)}&to=${day(offset)}`)).map(({ kg }) => kg).join();
  const weigh = async (kg) => {
    await button('Zapsat váhu').click();
    await page.locator('#weight').fill(kg);
    await dialogButton('Uložit').click();
  };
  /** Until no weight waits in the phone. */
  const allSent = () => until(async () => assert.equal(await page.locator('.unsent-weight').count(), 0), 40_000);
  return { kgs, weigh, allSent };
}
