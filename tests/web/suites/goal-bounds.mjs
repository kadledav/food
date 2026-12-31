// The goal: values that are too much or too little.

import assert from 'node:assert/strict';

import { day } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, api, changeProfile, goAnew, button, text } = await start();

const M = { kcal: null, protein: null, carbs: null, fat: null, fiber: null };
const LABEL = {
  kcal: 'Energie (kcal)',
  protein: 'Bílkoviny (g)',
  carbs: 'Sacharidy (g)',
  fat: 'Tuky (g)',
  fiber: 'Vláknina (g)',
};

await api('PUT', '/weights/' + day(-1), { kg: 70 });

await changeProfile({
  sex: 'female',
  height_cm: 172,
  birth_year: 1985,
  activity: 'light',
  goal: 'keep',
  pace: 0.25,
  target_weight_kg: null,
  manual: M,
});

await test('too much of each value: the field is opened and says it', async () => {
  for (const [n, v, w] of [
    ['kcal', '12000', /Energie musí být/],
    ['protein', '300', /Tolik bílkovin/],
    ['carbs', '1200', /Tolik sacharidů/],
    ['fat', '320', /Tolik tuku/],
    ['fiber', '90', /Tolik vlákniny/],
  ]) {
    await goAnew('/goal');
    const d = page.locator('details');
    assert.equal(await d.evaluate((e) => e.open), false, n);
    await d.locator('summary').click();
    await page.getByLabel(LABEL[n]).fill(v);
    await d.locator('summary').click();
    assert.equal(await d.evaluate((e) => e.open), false);
    await button('Uložit').click();
    await page.locator('#blame').waitFor();
    assert.match(await page.locator('#blame').innerText(), w);
    assert.equal(await d.evaluate((e) => e.open), true);
    assert.equal(await page.getByLabel(LABEL[n]).getAttribute('aria-invalid'), 'true');
    assert.equal(await page.evaluate(() => document.activeElement.getAttribute('aria-invalid')), 'true');
    await page.getByLabel(LABEL[n]).fill('');
    await button('Uložit').click();
    await page.getByText('Uloženo.').waitFor();
  }
});

await test('too little when losing: refused at its field; the target weight still at its own', async () => {
  for (const [n, v, w] of [
    ['kcal', '900', /Tak málo energie/],
    ['protein', '20', /Tak málo bílkovin/],
    ['carbs', '20', /Tak málo sacharidů/],
    ['fat', '10', /Tak málo tuku/],
    ['fiber', '5', /Tak málo vlákniny/],
  ]) {
    await changeProfile({ goal: 'lose', manual: M });
    await goAnew('/goal');
    await page.locator('details summary').click();
    await page.getByLabel(LABEL[n]).fill(v);
    await page.locator('details summary').click();
    await button('Uložit').click();
    await page.locator('#blame').waitFor();
    assert.match(await page.locator('#blame').innerText(), w);
    assert.equal(await page.getByLabel(LABEL[n]).getAttribute('aria-invalid'), 'true');
  }
  await changeProfile({ goal: 'lose', manual: M });
  await goAnew('/goal');
  await page.getByLabel('Cílová váha (kg)').fill('80');
  await button('Uložit').click();
  await page.locator('#blame').waitFor();
  assert.match(await page.locator('#blame').innerText(), /Cílová váha je vyšší/);
  assert.equal(await page.getByLabel('Cílová váha (kg)').getAttribute('aria-invalid'), 'true');
});

await test('too little without losing: allowed, one warning names all of it, the fields are open', async () => {
  await changeProfile({ goal: 'keep', manual: { ...M, fat: 20, fiber: 8, carbs: 30 } });
  await goAnew('/goal');
  const x = await text('.goal');
  assert.match(x, /Tak málo sacharidů, tuku a vlákniny aplikace nepovažuje za bezpečné/);
  assert.equal(await page.locator('.incomplete').count(), 1);
  assert.equal(await page.locator('details').evaluate((e) => e.open), true);
  await page.locator('.incomplete').scrollIntoViewIfNeeded();
});

await test('too much from an older version: the warning, and without a goal the field is still found', async () => {
  const st = await changeProfile({ goal: 'keep', manual: M });
  st.profile.manual.protein = 300;
  st.target.protein = 300;
  st.target.bounds = { ...st.target.bounds, protein: 'over_maximum' };
  await page.route('**/api/profile', (r) => (r.request().method() === 'GET' ? r.fulfill({ json: st }) : r.continue()));
  await goAnew('/goal');
  assert.match(await text('.goal'), /Tolik bílkovin aplikace nepovažuje za rozumné/);
  await page.getByText('Bez cíle', { exact: true }).click();
  await button('Uložit').click();
  await page.locator('#blame').waitFor();
  assert.ok(await page.getByLabel(LABEL.protein).isVisible());
  assert.match(await page.locator('#blame').innerText(), /Tolik bílkovin/);
  await page.unroute('**/api/profile');
});

await test('losing under the healthy range: said kindly, nothing is taken off', async () => {
  await changeProfile({ goal: 'lose', manual: M });
  await api('PUT', '/weights/' + day(-1), { kg: 52, sure: true });
  await goAnew('/goal');
  const b = (await api('GET', '/profile')).target.bounds;
  assert.equal(b.kcal, 'under_healthy');
  assert.match(await text('.goal'), /Váha je pod zdravým rozmezím, proto se nic neubírá\. Nejlíp ti s tím poradí lékař\./);
  await api('PUT', '/weights/' + day(-1), { kg: 70, sure: true });
});

await test('at the healthy limit losing is not offered as a new goal', async () => {
  await changeProfile({ goal: 'keep', manual: M });
  await api('PUT', '/weights/' + day(-1), { kg: 54.8, sure: true });
  await goAnew('/goal');
  const wants = page.getByRole('group', { name: 'Co chceš' });
  assert.deepEqual(await wants.locator('label').allInnerTexts(), ['Držet váhu', 'Přibrat', 'Bez cíle']);
  assert.match(await text('.goal'), /Hubnutí tu není, váha je na spodní hranici zdravého rozmezí nebo pod ní\./);
  await api('PUT', '/weights/' + day(-1), { kg: 70, sure: true });
  await goAnew('/goal');
  assert.equal(await wants.getByText('Zhubnout').count(), 1);
});

await end();
