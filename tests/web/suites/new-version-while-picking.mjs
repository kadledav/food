// A new version of the app while the camera or the gallery of the phone is open: the photo must not be lost.

import assert from 'node:assert/strict';

import { sleep } from '../lib/time.mjs';
import { hide, line, show, startVersions } from '../lib/versions.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow', isLoggedIn: false });
const { versions, testVersion } = await startVersions(world);
const file = await world.photo();

for (const [opener, confirm] of [
  ['Vyfotit', null],
  ['Můžu tohle?', null],
  ['Galerie', 'Zapsat'],
]) {
  for (const isWaiting of [false, true]) {
    await testVersion(
      `${opener}: ${isWaiting ? 'the version waits already' : 'the version comes meanwhile'}`,
      async ({ page, loads }) => {
        await versions.publish(page);
        if (isWaiting) {
          await page.locator('.left').click();
          await line(page);
        }
        if (opener === 'Galerie') await page.getByRole('button', { name: 'Jinak' }).click();
        const place = opener === 'Galerie' ? page.getByRole('group', { name: 'Nové jídlo' }) : page;
        const [chooser] = await Promise.all([
          page.waitForEvent('filechooser'),
          place.getByRole('button', { name: opener }).click(),
        ]);
        // iOS hides the page and shows it again while the picker opens.
        await hide(page);
        await sleep(200);
        await show(page);
        await sleep(200);
        await hide(page, isWaiting ? 45 : 0);
        await sleep(isWaiting ? 500 : 2500);
        await show(page);
        await sleep(1500);
        assert.equal(loads(), 1);
        if (isWaiting || (await page.locator('.new-version').count())) {
          await page.getByRole('button', { name: 'Načíst' }).click();
          await page.getByText('Teď to nejde').waitFor();
          assert.equal(loads(), 1);
        }
        await chooser.setFiles(file);
        // What is taken by the camera goes at once, the others have a form.
        if (confirm) {
          await page.locator('.capture-photo img').waitFor();
          await sleep(500);
          assert.equal(loads(), 1);
          await page.getByRole('button', { name: confirm, exact: true }).click();
        } else await (opener === 'Vyfotit' ? page.getByText('Zapsáno, počítá se') : page.locator('.answer .advice')).waitFor();
        await sleep(500);
        assert.equal(loads(), 1);
      },
    );
  }
}

await world.end();
