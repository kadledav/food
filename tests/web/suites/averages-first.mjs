// The overview begins with averages and the clearest finding.

import assert from 'node:assert/strict';
import { until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';
import { addLongDiary } from '../lib/diary.mjs';

const w = await start({ analysisDelay: 0 });
const { page, network, test, end, go, fresh, button, reads, text, settled, onAnotherPhone } = w;
/** Those of the fat; the ones of the fiber are among its details. */
const sources = page.locator('section:not(.nourishment) > .sources');
await addLongDiary(w);
await fresh();

await test('averages first', async () => {
  await go('/overview');
  await reads(/Posledních 7 dní \| [^|]+ až [^|]+ \| Hodnota[\s|]+Průměr na den\sCíl \| Energie/);
  const all = await text();
  assert.match(all, /Smažený sýr: \d+krát z \d+ potom potíže/);
  assert.match(all, /Energie \| \d \d{3} kJ \/ \| \d \d{3} kcal \| \d \d{3} kcal \| Tuky\s\d+ až \d+ g\slimit 50 g \| Sacharidy.*\| Váha 8\d(,\d)? kg, za týden/);
  assert.doesNotMatch(all, /akorát/);
  const heads = await page.locator('.overview h2').allInnerTexts();
  assert.ok(heads.indexOf('Váha') === heads.indexOf('Po dnech') + 1);
  assert.equal(await sources.locator('> li').count(), 3);
  await button('Víc jídel s tukem').click();
  assert.ok(await sources.locator('> li').count() > 3);
  assert.equal(await page.evaluate(() => document.activeElement.closest('li') !== null), true);
  await button(/Smažený sýr: /).click();
  await until(async () => assert.match(await page.evaluate(() => document.activeElement.textContent), /Co se opakuje/));
  assert.match(await text(), /Může to být náhoda/);
  await button('Měsíc').click();
  await reads(/Průměr stojí na \d+ celých dnech/);
  await page.locator('.icon-only[aria-label="Dřívější období"]').click();
  await reads(/Tuk/);
});

await test('what holds on fewer than a half of the days did not go well', async () => {
  let days = 0;
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/summary')) return null;
    const summary = JSON.parse(body);
    return JSON.stringify({ ...summary, complete: 7, fat: { ...summary.fat, days: 7, partly_over: 0 }, energy: { ...summary.energy, days, partly_over: 0 } });
  };
  for (days of [3, 4]) {
    await fresh();
    await go('/overview');
    await reads(/Povedlo se \| Tuk se vešel do limitu/, '.week');
    assert.equal(/Energie byla v cíli/.test(await text('.week')), days === 4, `${days} of 7`);
  }
  network.rewrite = null;
});

await test('the fat is not praised while a day with a hole is over the limit already', async () => {
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/summary')) return null;
    const summary = JSON.parse(body);
    return JSON.stringify({ ...summary, swap: null, complete: 6, low: 0, fat: { ...summary.fat, days: 6, partly_over: 1 } });
  };
  await fresh();
  await go('/overview');
  await reads(/Povedlo se/, '.week');
  assert.doesNotMatch(await text('.week'), /Tuk se vešel/);
  assert.match(await text('.week'), /Zkus příště \| Nejvíc tuku přineslo jídlo/);
  network.rewrite = null;
});

await test('nor is the energy, while a day with a hole is over its target', async () => {
  let over = 0;
  network.rewrite = (path, body) => {
    if (!path.startsWith('/api/summary')) return null;
    const { energy: { partly_over: _, ...energy }, ...summary } = JSON.parse(body);
    const known = over === null ? {} : { partly_over: over };
    return JSON.stringify({ ...summary, change: null, complete: 5, energy: { ...energy, days: 5, ...known } });
  };
  // A summary kept by an older version does not say it.
  for (over of [0, 1, null]) {
    await fresh();
    await go('/overview');
    await reads(/Povedlo se/, '.week');
    assert.equal(/Energie byla v cíli/.test(await text('.week')), over === 0, String(over));
  }
  network.rewrite = null;
});

await test('opened for the weight it shows the weight, first from the server and then remembered', async () => {
  await onAnotherPhone({ viewport: { width: 402, height: 874 } }, async (other) => {
    const placeOfWeight = () => other.evaluate(() => {
      const part = [...document.querySelectorAll('.overview h2')].find((one) => one.textContent === 'Váha').closest('section');
      return Math.round(part.getBoundingClientRect().top);
    });
    for (const visit of ['first', 'remembered']) {
      await other.goto('about:blank');
      await other.goto(`${network.url}/#/help`);
      await other.locator('details[data-item="Zapsat váhu"] summary').click();
      await other.getByRole('link', { name: 'Otevřít váhu' }).click();
      await other.getByText('Tečky jsou jednotlivá vážení').waitFor();
      await settled(other);
      await until(async () => {
        const top = await placeOfWeight();
        assert.ok(top >= 0 && top < 100, `${visit}: ${top}`);
      });
    }
    await other.goto(`${network.url}/#/overview`);
    await settled(other);
    assert.ok(await placeOfWeight() > 700, 'without scrolling it would not be in sight');
  });
});

await end();
