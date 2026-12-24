// The overview begins with averages and the clearest finding.

import assert from 'node:assert/strict';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';
import { addLongDiary } from '../lib/diary.mjs';

const w = await start({ analysisDelay: 0 });
const { page, network, test, end, go, fresh, button, reads, text } = w;
/** Those of the fat; the ones of the fiber are among its details. */
const sources = page.locator('section:not(.nourishment) > .sources');
await addLongDiary(w);
await fresh();

await test('averages first', async () => {
  await go('/prehled');
  await reads(/Posledních 7 dní \| Tuk průměr/);
  const all = await text();
  assert.match(all, /Smažený sýr: \d+krát z \d+ potom potíže/);
  assert.match(all, /Tuk průměr [\d,]+ g na den, limit 50 g \| Energie průměr \d \d{3}, cíl \d \d{3} kcal \| Váha 8\d(,\d)? kg, za týden/);
  assert.doesNotMatch(all, /akorát/);
  const heads = await page.locator('.overview h2').allInnerTexts();
  assert.ok(heads.indexOf('Váha') === heads.indexOf('Tuk') + 1);
  assert.equal(await sources.locator('> li').count(), 3);
  await button('Víc jídel s tukem').click();
  assert.ok(await sources.locator('> li').count() > 3);
  assert.equal(await page.evaluate(() => document.activeElement.closest('li') !== null), true);
  await button(/Smažený sýr: /).click();
  await until(async () => assert.match(await page.evaluate(() => document.activeElement.textContent), /Co se opakuje/));
  assert.match(await text(), /Může to být náhoda/);
  await button('Měsíc').click();
  await reads(/Průměr všech zapsaných dní/);
  await page.locator('.icon-only[aria-label="Dřívější období"]').click();
  await reads(/Tuk/);
});

await test('what holds on fewer than a half of the days did not go well', async () => {
  let days = 0;
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/summary')) return null;
    const summary = JSON.parse(body);
    return JSON.stringify({ ...summary, complete: 7, fat: { ...summary.fat, days: 7 }, energy: { ...summary.energy, days } });
  };
  for (days of [3, 4]) {
    await fresh();
    await go('/prehled');
    await reads(/Povedlo se \| Tuk se vešel do limitu/, '.week');
    assert.equal(/Energie byla v cíli/.test(await text('.week')), days === 4, `${days} of 7`);
  }
  network.rewrite = null;
});

await end();
