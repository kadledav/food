// A new version of the app found when the person comes back after a while.

import assert from 'node:assert/strict';

import { sleep, until } from '../lib/time.mjs';
import { forgetLoading, hide, line, show, startVersions } from '../lib/versions.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow', isLoggedIn: false });
const { versions, testVersion } = await startVersions(world);

await testVersion('back after hours, untouched since: loaded', async ({ page, name, loads }) => {
  await versions.publish(page);
  await page.locator('.left').click();
  await line(page);
  await forgetLoading(page);
  await hide(page, 45);
  await sleep(300);
  await show(page);
  await until(async () => assert.equal(await name(), versions.title()));
  assert.equal(loads(), 2);
});

await testVersion(
  'back after hours, the version is found only then: loaded; after a touch only the line',
  async ({ page, name, loads }) => {
    await forgetLoading(page);
    await page.locator('.left').click();
    await hide(page, 45);
    versions.number++;
    await show(page);
    await until(async () => assert.equal(await name(), versions.title()));
    await sleep(1000);
    assert.equal(loads(), 1);
    await forgetLoading(page);
    await hide(page, 45);
    versions.number++;
    versions.delay = 1500;
    await show(page);
    await page.locator('.left').click();
    await line(page);
    await sleep(1000);
    assert.equal(loads(), 1);
  },
);

await testVersion('back after ten minutes: only the line', async ({ page, loads }) => {
  await versions.publish(page);
  await page.locator('.left').click();
  await line(page);
  await forgetLoading(page);
  await hide(page, 10);
  await show(page);
  await sleep(1500);
  assert.equal(loads(), 1);
});

await testVersion('back after hours with a text half-written: stays', async ({ page, loads }) => {
  await versions.publish(page);
  await page.getByRole('button', { name: 'Jinak' }).click();
  await page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Napsat' }).click();
  await page.locator('#note').fill('kaše');
  await sleep(3000);
  await forgetLoading(page);
  await hide(page, 45);
  await show(page);
  await sleep(1500);
  assert.equal(loads(), 1);
  assert.equal(await page.locator('#note').inputValue(), 'kaše');
});

await world.end();
