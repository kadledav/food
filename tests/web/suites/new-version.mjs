// A new version of the app: loaded by itself only when nothing is lost by it.

import assert from 'node:assert/strict';

import { until, sleep } from '../lib/time.mjs';
import { startVersions, hide, line, show } from '../lib/versions.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow', isLoggedIn: false });
const { entries, end } = world;
const { versions, testVersion } = await startVersions(world);

await testVersion('opened and untouched: the new pages by themselves, one load more', async ({ page, name, loads }) => {
  versions.number++;
  await page.reload();
  await sleep(4000);
  assert.equal(await name(), versions.title());
  assert.equal(loads(), 2);
  assert.equal(await page.locator('.new-version').count(), 0);
});

await testVersion('never in a loop when every answer is a newer version', async ({ page, loads }) => {
  versions.isAlwaysNew = true;
  await page.reload();
  await sleep(7000);
  assert.equal(loads(), 2);
});

await testVersion('touched: a quiet line, and Načíst loads it', async ({ page, name, loads }) => {
  const old = await name();
  await versions.publish(page);
  await page.locator('.left').click();
  await line(page);
  assert.equal(await name(), old);
  assert.equal(loads(), 1);
  await page.getByRole('button', { name: 'Načíst' }).click();
  await until(async () => assert.equal(await name(), versions.title()));
});

await testVersion('an open sheet with a text stays, also when the app is left', async ({ page, loads }) => {
  await versions.publish(page);
  await page.getByRole('button', { name: 'Jinak' }).click();
  await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
  await page.locator('#note').fill('kaše a banán');
  await sleep(3500);
  assert.equal(loads(), 1);
  await hide(page);
  await sleep(1200);
  assert.equal(loads(), 1);
  assert.equal(await page.locator('#note').inputValue(), 'kaše a banán');
});

await testVersion('an editor with changes stays when the app is left', async ({ page, loads }) => {
  await versions.publish(page);
  await page.evaluate(() => {
    location.hash = '#/cil';
  });
  await page.getByText('Přibrat').click();
  await sleep(3500);
  await page.evaluate(() => document.activeElement.blur());
  await hide(page);
  await sleep(1200);
  assert.equal(loads(), 1);
  assert.ok(await page.getByLabel('Přibrat').isChecked());
});

await testVersion('left with nothing open: stays, the line is there', async ({ page, name, loads }) => {
  const old = await name();
  await versions.publish(page);
  await page.locator('.left').click();
  await line(page);
  await hide(page);
  await sleep(1200);
  await show(page);
  await sleep(1500);
  assert.equal(loads(), 1);
  assert.equal(await name(), old);
  assert.equal(await page.locator('.new-version').count(), 1);
});

await testVersion('a picker given up does not hold Načíst', async ({ page, name, loads }) => {
  await versions.publish(page);
  await Promise.all([page.waitForEvent('filechooser'), page.getByRole('button', { name: 'Vyfotit' }).click()]);
  await line(page);
  await page.evaluate(() => document.querySelector('#picked-photo').dispatchEvent(new Event('cancel')));
  await page.getByRole('button', { name: 'Načíst' }).click();
  await until(async () => assert.equal(await name(), versions.title()));
  // The app is seen a moment sooner than the page has loaded.
  await until(async () => assert.equal(loads(), 2));
});

await testVersion('a meal that waits survives the loading and is written once', async ({ page }) => {
  await page.evaluate(async () => {
    const { user } = await (await import('/js/api.js')).session();
    const { storeJob } = await import('/js/device.js');
    const now = new Date();
    const date = [now.getFullYear(), now.getMonth() + 1, now.getDate()].map((part) => String(part).padStart(2, '0')).join('-');
    await storeJob({
      key: crypto.randomUUID(),
      user: user.id,
      kind: 'meal',
      state: 'waiting',
      created: Date.now(),
      note: 'chléb',
      moment: { date, time: '08:00' },
      problem: null,
      small: null,
      large: null,
    });
  });
  versions.number++;
  await page.reload();
  await until(async () => assert.equal((await entries()).length, 1));
  await sleep(3000);
  assert.equal((await entries()).length, 1);
});

await end();
