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
    await world.go('/overview');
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

await withProposal('more energy is no more fat: with the diet its limit is told', async ({ api, go, network, page, text }) => {
  const { profile, revision } = await api('GET', '/profile');
  await api('PUT', '/profile', { revision, profile: { ...profile, diet: { ...profile.diet, limits: { ...profile.diet.limits, day: 47.5 } } } });
  for (const by of [150, -150]) {
    network.rewrite = (path, body) => {
      if (!path.startsWith('/api/energy')) return null;
      const { proposal, ...rest } = JSON.parse(body);
      return JSON.stringify({ ...rest, proposal: { ...proposal, kcal: proposal.present + by } });
    };
    await go('/x');
    await go('/overview');
    await page.getByText(/kcal na den místo|kcal na den/).first().waitFor();
    await until(async () => assert.equal(/Limit tuku zůstává 47,5 g\./.test(await text('.proposal')), by > 0, String(by)));
  }
  network.rewrite = null;
});
