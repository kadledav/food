// The proposal to change the energy of the goal, refused and accepted. A
// refused one does not come back soon, so each has a person of its own.

import assert from 'node:assert/strict';

import { addLongDiary } from '../lib/diary.mjs';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const withProposal = async (title, body) => {
  const world = await start();
  await addLongDiary(world, { hasTroubles: false });
  await world.test(title, async () => {
    await world.go('/prehled');
    await world.page.locator('.proposal').waitFor();
    await body(world);
  });
  await world.end();
};

await withProposal('refused: nothing changes, it is quiet, also after a lost answer', async ({ api, button, network, page }) => {
  const before = (await api('GET', '/profile')).target.kcal;
  const lost = network.rule('POST', /energy\/refuse$/, 'lose', 1);
  await button('Teď ne').click();
  await until(async () => assert.equal(await page.locator('.proposal').count(), 0));
  assert.equal(lost.hits, 1);
  assert.equal((await api('GET', '/profile')).target.kcal, before);
  assert.equal((await api('GET', '/energy')).reason.code, 'waiting');
});

await withProposal('accepted: once, also after a lost answer', async ({ api, button, network, page }) => {
  const { proposal } = await api('GET', '/energy');
  const lost = network.rule('POST', /energy\/accept$/, 'lose', 1);
  await button('Použít').click();
  await page.getByText(/Cíl je teď/).waitFor();
  await until(async () => assert.equal(await page.locator('.proposal').count(), 0));
  assert.equal(lost.hits, 1);
  assert.equal((await api('GET', '/profile')).target.kcal, proposal.kcal);
});
