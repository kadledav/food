// Two own taps one after the other on one phone with a bad signal: what the
// first one changes is no reason to refuse the second one.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';

const { page, network, test, end, api, entries, addEntry, openEntry, button, dialogButton, online } = await start({ beforeEach: 'startOver' });

const SCHNITZEL = item('smažený řízek', 200, 480, 38, 24, 22, 27, 2);
const SALAD = item('bramborový salát', 187, 260, 5, 30, 12, 15, 3);
const entry = (id) => api('GET', `/entries/${id}`);
const food = (name) => button(new RegExp(`^${name} `));
/** Of the last weeks: the calendar may offer any of the days first. */
const pastEntries = async () => (await Promise.all([...Array(40).keys()].map((ago) => entries(-ago)))).flat();
const weigh = async (grams) => {
  await page.getByLabel('Gramy', { exact: true }).fill(String(grams));
  await dialogButton('Uložit').click();
};

const FIRST = {
  'a portion': () => button('půlka porce').click(),
  'an amount': async () => {
    await food('smažený řízek').click();
    await weigh(150);
  },
  'an added fat': async () => {
    await button(/^Tuk navíc/).first().click();
    await button('Lžička 5 g').click();
  },
};
/** What is tapped next, what is chosen in its sheet, and what must come of it. */
const SECOND = {
  'Zbylo na zítra': [() => button('Zbylo na zítra'), () => dialogButton('celá porce').click(), async () => assert.equal((await entries(1)).length, 1)],
  'Na jiné dny': [() => button('Na jiné dny'), async () => {
    await page.locator('.calendar button:not([disabled])').first().click();
    await dialogButton('Zapsat').click();
  }, async () => assert.equal((await pastEntries()).length, 2)],
  'Mezi moje jídla': [() => button('Mezi moje jídla'), () => dialogButton('Uložit').click(), async () => assert.equal((await api('GET', '/meals')).length, 1)],
  'Zapsat znovu teď': [() => button('Zapsat znovu teď'), null, async () => assert.equal((await entries()).length, 2)],
  'another amount': [() => food('bramborový salát'), () => weigh(90), async (id) => assert.ok((await entry(id)).items.some(({ grams }) => grams === 90))],
  'Smazat záznam': [() => button('Smazat záznam'), null, async () => assert.equal((await entries()).length, 0)],
};

for (const [condition, prepare] of [
  // The sheet of the second one is open while the first one gets through.
  ['on a slow network', (id) => { for (const method of ['PUT', 'POST']) network.rule(method, new RegExp(`/entries/${id}`), 'slow', 1, 900); }],
  ['with a lost answer', (id) => { for (const method of ['PUT', 'POST']) network.rule(method, new RegExp(`/entries/${id}`), 'lose', 1); }],
  ['without a signal', () => { network.down = true; }],
]) for (const [first, tap] of Object.entries(FIRST)) await test(`${first} ${condition}, and then another tap`, async () => {
  for (const [second, [target, choose, check]] of Object.entries(SECOND)) {
    // That one never waits for a signal.
    if (condition === 'without a signal' && second === 'Mezi moje jídla') continue;
    for (const { id } of [...await pastEntries(), ...await entries(1)]) await api('DELETE', `/entries/${id}`);
    const { id } = await addEntry(0, '00:02', 'lunch', 'Řízek se salátem', [SCHNITZEL, SALAD]);
    await openEntry(id);
    prepare(id);
    await tap();
    await target().click();
    if (choose && !network.down) await sleep(1500);
    await choose?.();
    network.clear();
    await online();
    await until(() => check(id), 30_000).catch((problem) => { throw new Error(`${second}: ${problem.message}`); });
    assert.doesNotMatch(await page.locator('#notice').innerText(), /mezitím/, second);
  }
});

await end();
