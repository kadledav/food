// The weight is reached: keeping it is offered once, and once it is said that
// it went away.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, go, button, text, reads, changeProfile } = await start();

const weighFor = async (kg, { from = 27, to = 0 } = {}) => {
  for (let back = from; back >= to; back -= 3) await api('PUT', `/weights/${day(-back)}`, { kg, sure: true });
};
const goal = async () => (await api('GET', '/profile')).profile.goal;
const reached = async () => {
  await changeProfile({ goal: null });
  await weighFor(63);
  await changeProfile({ height_cm: 170, birth_year: 1985, sex: 'female', activity: 'light', goal: 'lose', pace: 0.25, target_weight_kg: 60 });
  await weighFor(60);
};
const OFFER = 'Cílová váha je tady';
const AWAY = 'Váha se trochu posunula';
const heading = (name) => page.getByRole('heading', { name });

await test('offered at the target weight: a refusal is for good', async () => {
  await reached();
  await go('/overview');
  await heading(OFFER).waitFor();
  assert.match(await text('.proposal'), /60 kg \| Teď ji můžeš jen držet/);
  await button('Teď ne').click();
  await heading(OFFER).waitFor({ state: 'detached' });
  assert.equal(await goal(), 'lose');
  await go('/overview');
  await page.getByText('Zapsat váhu').waitFor();
  assert.equal(await heading(OFFER).count(), 0);
});

await test('one tap keeps it, also when the answer is lost', async () => {
  await changeProfile({ target_weight_kg: 59.9 });
  await go('/overview');
  await heading(OFFER).waitFor();
  const lost = network.rule('POST', /\/keeping\/accept/, 'lose', 1);
  await button('Držet a hlídat', { exact: true }).click();
  await heading(OFFER).waitFor({ state: 'detached' });
  assert.equal(lost.hits, 1);
  assert.equal(await goal(), 'keep');
  await reads(/Držíš 59,9 kg\./, '.overview');
  assert.doesNotMatch(await text('.overview'), /Na cílové váze už jsi|k cíli nesměřuje/);
  // The other places say the same.
  await go('/settings');
  await reads(/Držet váhu/);
});

await test('it went away: said once, with one thing to do', async () => {
  const target = async () => (await api('GET', '/profile')).target.kcal;
  const before = await target();
  await weighFor(61.9);
  assert.equal(await target(), before, 'more weight gives no more food');
  await go('/overview');
  await heading(AWAY).waitFor();
  const said = await text('.went-away');
  assert.match(said, /Trend je teď 61,9 kg, to je o 2 kg víc než 59,9 kg, které držíš\./);
  assert.match(said, /pomalu: v cíli zvol Zhubnout a 0,25 kg týdně/);
  await button('Rozumím').click();
  await heading(AWAY).waitFor({ state: 'detached' });
  await go('/overview');
  await page.getByText('Zapsat váhu').waitFor();
  assert.equal(await heading(AWAY).count(), 0);
  await api('PUT', `/weights/${day()}`, { kg: 62.4, sure: true });
  await go('/overview');
  await page.getByText('Zapsat váhu').waitFor();
  assert.equal(await heading(AWAY).count(), 0);
});

await test('the way to the goal; under it another thing to do', async () => {
  await changeProfile({ goal: null });
  await weighFor(60);
  await changeProfile({ goal: 'keep' });
  await weighFor(61.9);
  await go('/overview');
  await button('Otevřít cíl').click();
  await page.waitForURL(/#\/goal/);
  await until(async () => assert.equal((await api('GET', '/keeping')).away, null));
  await page.getByText('Zhubnout', { exact: true }).waitFor();

  await changeProfile({ goal: null });
  await weighFor(60);
  await changeProfile({ goal: 'keep' });
  await weighFor(58);
  await go('/overview');
  await heading(AWAY).waitFor();
  assert.match(await text('.went-away'), /o 1,9 kg míň .*přidej si na den trochu jídla/);
  assert.equal(await button('Otevřít cíl').count(), 0);
});

await end();
