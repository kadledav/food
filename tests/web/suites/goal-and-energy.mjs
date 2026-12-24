// From the first goal to the overview: energy, weight, trend.

import assert from 'node:assert/strict';

import { day, sleep } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const { context, page, network, test, end, api, addEntry, settled, go, button, link, text } = await start();

/** A number as the app shows it. */
const nb = (number) => number.toLocaleString('cs-CZ').replace(/\u00a0/g, ' ');
const profileState = () => api('GET', '/profile');
const today = () => api('GET', `/days/${day()}`);
const save = () => button('Uložit', { exact: true }).click();

for (let d = 1; d <= 12; d++) {
  if (d === 5) continue;
  await addEntry(-d, '12:00', 'lunch', 'Oběd ' + d, [item('jídlo', 500, 900, 40, 100, d === 3 ? 45 : 18, d === 3 ? 55 : 21)]);
  await addEntry(-d, '18:00', 'dinner', 'Večeře', [item('jídlo', 300, 600, 30, 60, 10, 12)]);
}

await addEntry(0, '12:00', 'lunch', 'Kuře s rýží', [item('kuře', 300, 500, 40, 50, 8, 10)]);

await go('/');

await test('without the goal nothing about energy left', async () => {
  assert.equal(await page.locator('.left-energy').count(), 0);
  assert.match(await text('.values'), /Energie/);
});

await test('goal: from the settings, everything on one page', async () => {
  await link('Nastavení').click();
  await link('Nastavit cíl').click();
  await page.getByText('Zhubnout', { exact: true }).click();
  assert.ok(await page.getByLabel('0,25 kg týdně').isChecked());
  await page.getByLabel('Výška (cm)').fill('170');
  await page.getByLabel('Rok narození').fill('1985');
  await page.getByLabel('Váha dnes (kg)').fill('70,5');
  await page.getByText('Žena').click();
  await page.getByLabel('Pohyb').selectOption('light');
  await page.getByLabel('Cílová váha (kg)').fill('63,5');
  await save();
  await page.getByText('Na den z toho vychází').waitFor();
  const s = await profileState();
  assert.equal(s.profile.goal, 'lose');
  assert.equal(s.profile.pace, 0.25);
  assert.equal(s.profile.target_weight_kg, 63.5);
  assert.equal(s.weight_kg, 70.5);
  assert.match(await text('.targets'), new RegExp('Energie \\| ' + nb(s.target.kcal) + ' kcal'));
});

await test('goal: refusals stand at their field', async () => {
  const said = async (label, value, words) => {
    await page.getByLabel(label).fill(value);
    await save();
    const e = page.locator('.field .error');
    await e.waitFor();
    const x = (await e.innerText()).replace(/\u00a0/g, ' ');
    assert.match(x, words);
    assert.equal(await page.getByLabel(label).getAttribute('aria-invalid'), 'true');
  };
  await said('Rok narození', '2090', /narození/);
  await page.getByLabel('Rok narození').fill('1985');
  await said('Cílová váha (kg)', '40', /váha/);
  await page.getByLabel('Cílová váha (kg)').fill('63,5');
  await said('Výška (cm)', 'abc', /centimetrech/);
  await page.getByLabel('Výška (cm)').fill('170');
  await page.getByText('Zadat hodnoty ručně').click();
  await said('Energie (kcal)', '700', /energie/);
  await page.getByLabel('Energie (kcal)').fill('1700');
  await save();
  await page.getByText('zadáno ručně').waitFor();
  assert.equal(await page.locator('.field .error').count(), 0);
  assert.equal((await profileState()).target.kcal, 1700);
  await page.getByLabel('Energie (kcal)').fill('');
  await save();
  await sleep(500);
  assert.equal(await page.getByText('zadáno ručně').count(), 0);
});

await test('goal: unsaved changes ask', async () => {
  await page.getByText('Přibrat').click();
  await link('Zpět').click();
  await page.getByRole('dialog').getByRole('button', { name: 'Zůstat' }).click();
  await page.getByText('Zhubnout', { exact: true }).click();
  await link('Zpět').click();
  await page.getByText('Zhubnout 0,25 kg týdně').waitFor();
});

await test('goal: every bound is explained in words', async () => {
  const seen = [];
  const s0 = await profileState();
  for (const [name, x, kg, words] of [
    [
      'floor',
      { height_cm: 155, birth_year: 1960, activity: 'sedentary', pace: 0.5, target_weight_kg: null },
      50,
      /bylo by to málo|i v klidu/,
    ],
    ['minor', { birth_year: new Date().getFullYear() - 16, target_weight_kg: null }, 70, /osmnácti/],
    ['target_weight', { target_weight_kg: 70 }, 70, /Cílová váha už je blízko/],
  ]) {
    await api('PUT', '/weights/' + day(), { kg, sure: true });
    const s = await profileState();
    const r = await api('PUT', '/profile', { revision: s.revision, profile: { ...s0.profile, ...x } });
    await go('/cil');
    const w = await text('.goal section');
    seen.push(name + '=' + r.target.bounds.kcal);
    assert.match(w, words);
  }
  await api('PUT', '/weights/' + day(), { kg: 70.5, sure: true });
  await api('PUT', '/profile', { revision: (await profileState()).revision, profile: s0.profile });
});

await test('day: energy under the fat, as the server says', async () => {
  await go('/');
  await page.reload();
  await page.locator('.left-energy').waitFor();
  const d = await today();
  const x = await text('.left-energy');
  assert.match(x, new RegExp(`^Zbývá ${nb(d.energy.left)} kcal z ${nb(d.energy.target)}$`));
  const [fat, energy] = await Promise.all(
    ['.left-amount strong', '.left-energy strong'].map((s) =>
      page
        .locator(s)
        .first()
        .evaluate((e) => [parseFloat(getComputedStyle(e).fontSize), e.getBoundingClientRect().top]),
    ),
  );
  assert.ok(fat[0] > 2 * energy[0] && fat[1] < energy[1]);
});

await test('entry and answer: the effect on energy', async () => {
  const d = await today();
  await go(`/zaznam/${day()}/${d.entries[0].id}`);
  let x = await text('.energy-effect');
  assert.match(x, new RegExp(`Energie 500 kcal, pak dnes zbývá ${nb(d.energy.left)} kcal`));
  const m = Buffer.from(JSON.stringify({ key: newKey(), note: 'abc' }));
  const q = await (
    await context.request.post(`${network.url}/api/queries?meta=${m.length}&thumb=0`, {
      data: m,
      headers: { 'content-type': 'application/octet-stream' },
    })
  ).json();
  await settled();
  const a = (await api('GET', '/queries/' + q.id)).dishes[0];
  await go('/dotaz/' + q.id);
  x = await text('.energy-effect');
  assert.match(x, new RegExp(`Energie ${nb(a.totals.kcal)} kcal, pak dnes zbude ${nb(a.after.kcal)} kcal`));
  await button('Dám si tohle').click();
  await page.getByRole('dialog').getByRole('button', { name: 'celá porce' }).click();
  await page.locator('.written').first().waitFor();
  await settled();
  const d2 = await today();
  x = await text('.energy-effect');
  assert.match(x, new RegExp(`pak dnes zbývá ${nb(d2.energy.left)} kcal`));
});

await test('over the target: said kindly, not in red', async () => {
  const e = await addEntry(0, '13:00', 'lunch', 'Dort', [item('dort', 400, 2500, 10, 200, 3)]);
  await go('/');
  const d = await today();
  const x = await text('.left-energy');
  assert.match(x, new RegExp(`Energie o ${nb(d.energy.eaten - d.energy.target)} kcal nad cíl`));
  const [color, ink] = await page
    .locator('.left-energy')
    .evaluate((e) => [getComputedStyle(e).color, getComputedStyle(document.body).color]);
  assert.equal(color, ink);
  await api('DELETE', '/entries/' + e.id);
});

await test('overview: few weights say why there is no estimate', async () => {
  await go('/prehled');
  const x = await text('.overview > section');
  const w = await api('GET', `/weights/trend?from=${day(-60)}&to=${day()}`);
  assert.ok(x.includes(w.goal.reason.message));
});

for (let d = 80; d >= 2; d -= 3)
  await api('PUT', '/weights/' + day(-d), { kg: Math.round((70.1 + d * 0.045 + Math.sin(d) * 0.5) * 10) / 10, sure: true });

await test('weight: two taps, unusual one asks', async () => {
  await go('/');
  await button('Jinak').click();
  await button('Zapsat váhu').click();
  assert.equal(await page.evaluate(() => document.activeElement.id), 'weight');
  await page.keyboard.type('180');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await page.getByText('Opravdu 180 kg?').first().waitFor();
  await button('Opravit').click();
  await settled();
  assert.equal((await profileState()).weight_kg, 70.5);
  await page.locator('#weight').fill('70,1');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await sleep(500);
  assert.equal((await profileState()).weight_kg, 70.1);
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('weight: an unusual one when sure', async () => {
  await go('/prehled');
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill('80');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await button('Ano, uložit').click();
  await settled();
  assert.equal((await profileState()).weight_kg, 80);
  await page.getByText('Všechna vážení').click();
  await page.locator('details').last().locator('.again').first().click();
  await page.locator('#weight').fill('70,1');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  if (await button('Ano, uložit').count()) await button('Ano, uložit').click();
  await settled();
  assert.equal((await profileState()).weight_kg, 70.1);
});

await test('overview: numbers of the server, trend and an estimate in months', async () => {
  await go('/prehled');
  const st = await api('GET', `/statistics?from=${day(-6)}&to=${day()}`),
    wk = await api('GET', '/weeks/' + day()),
    w = await api('GET', `/weights/trend?from=${day(-60)}&to=${day()}`);
  const x = await text('.overview');
  assert.ok(!x.includes('Průměr'), 'one summary only');
  assert.ok(x.includes(`Tuk ${Math.round(wk.fat.eaten)} g`), x.slice(0, 400));
  {
    const n = (await api('GET', `/statistics?from=${day(-6)}&to=${day()}`)).days.filter(
      (d) => d.finished && (d.kcal > 0 || d.missing === 0),
    ).length;
    assert.ok(x.includes(`Přes limit byl 1 den z ${n}. Dnešek se počítá, až skončí.`));
  }
  assert.ok(x.includes(nb(wk.energy.eaten) + ' kcal'));
  assert.ok(w.goal.estimate);
  assert.match(x, /Na 63,5 kg to při stejném tempu vychází asi na/);
  assert.ok(!/estimate|undefined|NaN|null/.test(x));
  assert.equal(await page.locator('.chart').count(), 3);
  assert.match(await page.locator('.chart').first().getAttribute('aria-label'), /Tuk po dnech, limit 50.g. Přes limit byl 1.den/);
});

await test('overview: a tap on a day tells about it and opens it', async () => {
  const box = await page.locator('.chart').first().boundingBox();
  await page
    .locator('.chart')
    .first()
    .click({ position: { x: box.width * (3.5 / 7), y: box.height / 2 } });
  const x = await text('.chosen >> nth=0');
  assert.match(x, /67 z 50 g tuku, přes limit, 1 500 kcal/);
  await page.locator('.chosen').first().getByRole('link', { name: 'Otevřít' }).click();
  await settled();
  assert.ok(page.url().endsWith('/den/' + day(-3)));
});

await test('overview: where the fat came from', async () => {
  await go('/prehled');
  const st = await api('GET', `/statistics?from=${day(-6)}&to=${day()}`);
  const row = page.locator('.sources li').first();
  const e = st.fat_sources[0].entry;
  if (e) {
    await row.locator('a').click();
    await settled();
    assert.match(page.url(), new RegExp(`/zaznam/${e.date}/\\d+$`));
  } else assert.equal(await row.locator('a').count(), 0);
});

await test('overview: month, earlier and later', async () => {
  await go('/prehled');
  await button('Měsíc').click();
  await settled();
  const mo = await api('GET', `/statistics?from=${day(-29)}&to=${day(-1)}`);
  const mx = await text('.overview');
  {
    const n = (await api('GET', `/statistics?from=${day(-29)}&to=${day()}`)).days.filter(
      (d) => d.finished && (d.kcal > 0 || d.missing === 0),
    ).length;
    assert.ok(mx.includes(`Přes limit byl 1 den z ${n}.`));
  }
  assert.ok(
    mx.includes(`Průměr všech zapsaných dní bez dneška je ${Math.round(mo.average.fat_high)} g, limit 50 g.`),
    mx.slice(0, 300),
  );
  assert.equal(await page.getByText('Posledních 7 dní').count(), 0);
  await button('Dřívější období').click();
  await page.getByText('V tomhle období není nic zapsané.').waitFor();
  await button('Pozdější období').click();
  await page.locator('.sources').waitFor();
});

await test('overview without the diet: a target is not a limit', async () => {
  const s0 = await profileState();
  await api('PUT', '/profile', {
    revision: s0.revision,
    profile: { ...s0.profile, diet: { ...s0.profile.diet, enabled: false } },
  });
  await go('/prehled');
  await button('Měsíc').click();
  await settled();
  const x = await text('.overview');
  assert.ok(!/limit/.test(x), x);
  assert.match(x, /cíl \d+ g/);
  assert.equal(await page.locator('.chart-over').count(), 0);
  await go('/');
  const y = await text('.day-top');
  assert.match(y, /Zbývá \| [\d ]+ kcal/);
  await api('PUT', '/profile', { revision: (await profileState()).revision, profile: s0.profile });
});

await test('overview: too little for some days is asked about kindly', async () => {
  const days = [];
  for (let d = 1; d <= 4; d++) {
    const x = await api('GET', '/days/' + day(-d));
    for (const e of x.entries) {
      days.push([d, e]);
      await api('DELETE', '/entries/' + e.id);
    }
    await addEntry(-d, '12:00', 'lunch', 'Polévka', [item('polévka', 300, 200, 5, 20, 3)]);
  }
  await go('/prehled');
  const x = await text('.balance');
  assert.match(x, /4 dny po sobě/);
  assert.ok(!/Energie|cíl/.test(x));
  assert.match(await text('.overview'), /Průměr všech zapsaných dní bez dneška je/);
});

await test('overview without a signal: the last known state', async () => {
  network.down = true;
  await page.evaluate(() => {
    location.hash = '#/';
  });
  await settled();
  await page.evaluate(() => {
    location.hash = '#/prehled';
  });
  await page.getByText('Bez signálu. Tohle je poslední známý stav.').waitFor();
  assert.equal(await page.locator('.chart').count(), 3);
  await button('Dřívější období').click();
  await page.getByText('Tohle období telefon nezná').waitFor();
  await button('Zapsat váhu').click();
  await page.locator('#weight').fill('70');
  await page.getByRole('dialog').getByRole('button', { name: 'Uložit' }).click();
  await page.getByText('Váha čeká v telefonu').waitFor();
  network.down = false;
});

await end();
