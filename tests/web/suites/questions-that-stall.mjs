// A question that gets no answer, and what does not have to wait for something else.

import assert from 'node:assert/strict';

import { sleep, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { context, page, network, test, end, entries, questions, settled, button, reads, takePhoto, ask } = await start({
  serviceWorkers: 'allow',
  analysisDelay: 0.2,
  beforeEach: 'startOver',
});

const ASK = /^\/api\/queries\?/;
const MEAL = /^\/api\/entries\/analyse/;

await test('a question does not wait for a photo of a meal', async () => {
  network.rule('POST', MEAL, 'hold', 9);
  await takePhoto('Vyfotit');
  await button('Zapsat', { exact: true }).click();
  await page.locator('.left').waitFor();
  const s = Date.now();
  await ask('abc');
  assert(Date.now() - s < 5000);
  assert.equal((await entries()).length, 0);
  network.clear();
  await sleep(3000);
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await untilTrue(async () => (await entries()).length === 1, 15000);
});

await test('a refused meal does not stop a question nor other meals', async () => {
  const bad = await context.newCDPSession?.(page).catch(() => null);
  network.rule('POST', MEAL, 'cut', 1);
  await button('Jinak').click();
  await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
  await page.locator('textarea').first().fill('rohlík');
  await button('Zapsat', { exact: true }).click();
  await ask('abc');
  await untilTrue(async () => (await entries()).length === 1, 20000);
});

await test('a stalled question: a button after 10 s, then it goes', async () => {
  network.rule('POST', ASK, 'hold', 1);
  await ask('abc', { isAwaited: false });
  await reads(/Odesílá se/);
  await button('Zkusit znovu').waitFor({ timeout: 12500 });
  await reads(/dlouho/);
  await button('Zkusit znovu').click();
  await page.locator('.advice').waitFor({ timeout: 6000 });
  assert.equal((await questions()).length, 1);
});

await test('a stalled question goes again when the signal is back', async () => {
  network.rule('POST', ASK, 'hold', 1);
  await ask('abc', { isAwaited: false });
  await sleep(3500);
  const s = Date.now();
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await page.locator('.advice').waitFor({ timeout: 6000 });
  assert.equal((await questions()).length, 1);
});

await test('a stalled text question gives up by itself', async () => {
  network.rule('POST', ASK, 'hold', 1);
  await ask('abc', { isAwaited: false });
  await page.locator('.advice').waitFor({ timeout: 32000 });
  assert.equal((await questions()).length, 1);
});

await test('asked too long ago: still answered', async () => {
  network.down = true;
  await ask('abc', { isAwaited: false });
  await settled();
  await page.evaluate(
    () =>
      new Promise((r) => {
        const o = indexedDB.open('food', 1);
        o.onsuccess = () => {
          const s = o.result.transaction('meals', 'readwrite');
          const st = s.objectStore('meals');
          st.getAll().onsuccess = (e) => {
            for (const j of e.target.result) {
              j.created -= 8 * 864e5;
              st.put(j);
            }
          };
          s.oncomplete = () => {
            o.result.close();
            r();
          };
        };
      }),
  );
  network.down = false;
  await page.reload();
  await page.locator('.advice').waitFor({ timeout: 15000 });
  assert.equal((await questions()).length, 1);
});

await end();
