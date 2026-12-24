// The report for a doctor: on the screen and on paper.

import assert from 'node:assert/strict';

import { addLongDiary } from '../lib/diary.mjs';
import { day, now, until } from '../lib/time.mjs';
import { start, engine, item, newKey, YOGURT, OUTPUT } from '../lib/world.mjs';

const { page, network, test, end, api, addPhotoEntry, analysed, changeProfile, wipe, settled, go, fresh, button, link, text } =
  await start();

await page.addInitScript(() => {
  window.printed = 0;
  window.print = () => {
    window.printed++;
  };
});
await page.reload();
const seen = () => page.locator('.paper').waitFor();

await test('empty period: said so', async () => {
  await go('/pro-lekare');
  await seen();
  assert.match(await text('.paper'), /není nic zapsané/);
});

await test('names packages and doubts', async () => {
  await wipe();
  await api('GET', '/barcodes/' + '8590000000121');
  await api('GET', '/barcodes/' + YOGURT);
  const at = now();
  await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: at,
    flags: [],
    items: [{ code: '8590000000121', grams: 400 }],
  });
  await api('POST', '/troubles', { key: newKey(), date: day(), time: at, strength: 2 });
  await go('/pro-lekare');
  await page.locator('.paper').waitFor();
  const x = await text('.paper');
  assert.match(x, /U části jídel jsou z obalů výrobků/);
  assert.match(x, /0 g, možná až 13 g tuku/);
  assert.ok(!/, 13 g tuku/.test(x));
  for (const tr of (await api('GET', '/days/' + day())).troubles) await api('DELETE', '/troubles/' + tr.id);
  await wipe();
  await api('POST', '/entries', {
    key: newKey(),
    date: day(),
    time: at,
    flags: [],
    title: 'Pečeně',
    items: [item('pečeně', 300, 400, 20, 20, 30)],
  });
  await fresh();
  await go('/pro-lekare');
  await page.locator('.paper').waitFor();
  assert.ok(!/obalů/.test(await text('.paper')));
  await wipe();
});

await wipe();

await addLongDiary({ api, addPhotoEntry, analysed, changeProfile });

await api('POST', '/entries', {
  key: newKey(),
  date: day(),
  time: '00:01',
  meal: 'breakfast',
  title: 'Rohlík',
  items: [item('rohlík', 45, 130, 4, 26, 1, 1)],
  flags: [],
});

await test('reached from the overview and from the settings; the export says what is missing', async () => {
  await go('/nastaveni');
  await link('Zpráva pro lékaře').waitFor();
  assert.match(await text('.settings'), /nejsou fotky, dotazy, profil s cíli.*Není to záloha/);
  await link('Zpráva pro lékaře').scrollIntoViewIfNeeded();
  await go('/prehled');
  await link('Zpráva pro lékaře').click();
  await seen();
});

await test('the paper: diary first, incomplete days marked, troubles with meals', async () => {
  const x = await text('.paper');
  assert.match(x, /Neúplný den/);
  assert.match(x, /tlak po jídle/);
  assert.match(x, /odhad/);
  assert.match(x, /Může to být náhoda/);
  assert.ok(x.indexOf('Zápisy') < x.indexOf('Tuk'));
  assert.match(await page.title(), /^Jídelníček \d+\. \d+\. \d{4} až/);
  await page.evaluate(() => scrollTo(0, 0));
  await page.screenshot({ path: `${OUTPUT}/c-d-page-${engine}.png`, fullPage: true });
  await button('Vytisknout nebo uložit PDF').click();
  assert.equal(await page.evaluate(() => window.printed), 1);
});

await test('three months, a longer period refused, nothing old stays to print', async () => {
  await button('Tři měsíce').click();
  await until(async () => assert.match(await text('.paper'), /z 90 dnů/));
  await page.getByLabel('Od', { exact: true }).fill(day(-120));
  await page.getByText('Najednou jde nejvýš 92 dní').waitFor();
  assert.equal(await page.locator('.paper').count(), 0);
  assert.equal(await button('Vytisknout').count(), 0);
  await page.getByLabel('Od', { exact: true }).fill(day(-91));
  await seen();
});

await test('without a signal: said so, tried again', async () => {
  network.down = true;
  await button('Měsíc', { exact: true }).click();
  await page.getByText('Bez signálu zpráva').waitFor();
  assert.equal(await page.locator('.paper').count(), 0);
  network.down = false;
  await button('Zkusit znovu').click();
  await seen();
});

await test('printed: white, only the paper, also from the dark', async () => {
  await page.emulateMedia({ media: 'print', colorScheme: 'dark' });
  await settled();
  assert.equal(await page.getByRole('heading', { name: 'Zpráva pro lékaře' }).isVisible(), false);
  assert.equal(await page.locator('.bar').isVisible(), false);
  const col = await page.evaluate(() =>
    [document.documentElement, document.body, document.querySelector('.paper')].map(
      (e) => getComputedStyle(e).backgroundColor + getComputedStyle(e).color,
    ),
  );
  assert.ok(
    col.every((x) => x === 'rgb(255, 255, 255)rgb(0, 0, 0)'),
    col.join(),
  );
  if (engine === 'chromium') await page.pdf({ path: OUTPUT + '/c-d-report.pdf', format: 'A4', preferCSSPageSize: false });
  else await page.screenshot({ path: OUTPUT + '/c-d-print-webkit.png', fullPage: true });
  await page.emulateMedia({ media: null, colorScheme: 'dark' });
  await page.evaluate(() => scrollTo(0, 0));
});

await test('the title is back after leaving', async () => {
  await go('/');
  await settled();
  assert.equal(await page.title(), 'Jídelníček');
});

await end();
