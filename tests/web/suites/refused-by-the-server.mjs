// What the server refused: said, not counted, and put right in its own form.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start, item, newKey } from '../lib/world.mjs';

const { page, network, test, end, api, entries, addEntry, wipe, go, button, link, text } = await start({
  beforeEach: 'startOver',
});

const left = () => text('.left');
/** Everything that waits in the phone. */
const jobs = () =>
  page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).map(({ kind, state }) => ({ kind, state })));

await test('a refused product: not counted, said, put right', async () => {
  await wipe();
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
  await page.getByLabel('Čísla pod kódem').fill('8590000000022');
  await button('Najít').click();
  await page.locator('.advice').waitFor();
  network.rule('POST', /entries$/, 'refuse', 9);
  await button('Zapsat').click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  const x = await text('.day');
  assert.match(await left(), /50 g tuku/);
  assert.ok(!/Zkusit znovu|přes limit|Čeká na odeslání/.test(x));
  assert.match(x, /Tohle server nevezme/);
  network.rules = [];
  await button('Upravit').click();
  await page.locator('.advice').waitFor();
  await link('Zpět').click();
  await until(async () => assert.match(await text('.day'), /Načtené kódy/));
  await page.locator('.meals .meal').first().click();
  await page.getByLabel('Jiné množství').fill('30');
  await sleep(900);
  await button('Zapsat').click();
  await until(async () => assert.equal((await entries())[0]?.items[0].grams, 30));
  await wipe();
});

await test('a refused meal seen by the model: back to the form with the photo', async () => {
  await go('/');
  network.rule('POST', /entries.analyse/, 'refuse', 9);
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Vyfotit').click()]);
  await ch.setFiles(codePhoto('8590000000022', { module: 2.4 }));
  await page.locator('.capture img').waitFor();
  await page.getByLabel('Poznámka').fill('talíř');
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  const x = await text('.day');
  assert.ok(!/Zkusit znovu|bez hodnot|neznám/i.test(x));
  network.rules = [];
  await page.reload();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  await button('Upravit').click();
  await page.locator('.capture img').waitFor();
  assert.equal(await page.getByLabel('Poznámka').inputValue(), 'talíř');
  assert.ok(!/Nezapsalo/.test(await text('.day')));
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.equal((await entries()).length, 1));
  await wipe();
});

await test('a refused copy of a meal: the editor with its values, leaving keeps it', async () => {
  const e = await api('POST', '/entries', {
    key: newKey(),
    date: day(-1),
    time: '08:00',
    title: 'Kaše',
    items: [item('kaše', 150, 195, 4, 42, 8), item('med', 10, 30, 0, 8, 0)],
  });
  await go(`/zaznam/${day(-1)}/${e.id}`);
  network.rule('POST', /copy|entries$/, 'refuse', 9);
  await button('Na jiné dny').click();
  await page.locator('.calendar .today').click();
  await page.locator('dialog').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.match(await text('.entry'), /Nezapsalo se/));
  assert.ok(!/Zkusit/.test(await text('.written.copied')));
  await link('Ukázat').click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  assert.match(await left(), /50 g tuku/);
  await button('Upravit').click();
  await page.getByRole('heading', { name: 'Upravit jídlo' }).waitFor();
  assert.equal(await page.getByLabel('Gramy').count(), 2);
  assert.equal(await page.getByLabel('Název jídla').inputValue(), 'Kaše');
  await link('Zpět').click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  await button('Upravit').click();
  await page.getByLabel('Gramy').first().fill('75');
  network.rules = [];
  network.rule('POST', /entries$/, 'cut', 99);
  await button('Uložit').click();
  await until(async () => assert.match(await text('.day'), /Čeká na odeslání/));
  assert.match(await left(), /46 g tuku/);
  network.rules = [];
  await page.evaluate(() => dispatchEvent(new Event('online')));
  const n = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  }, 40000);
  assert.deepEqual(
    n.items.map((i) => [i.name, i.grams, i.fat]),
    [
      ['kaše', 75, 4],
      ['med', 10, 0],
    ],
  );
  await wipe();
});

await test('a refused meal whose origin is gone, and Smazat', async () => {
  const id = await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    const n = new Date();
    const time = `${String(n.getHours()).padStart(2, '0')}:${String(n.getMinutes()).padStart(2, '0')}`;
    const date = `${n.getFullYear()}-${String(n.getMonth() + 1).padStart(2, '0')}-${String(n.getDate()).padStart(2, '0')}`;
    return (
      await q.send({
        kind: 'again',
        source: { entry: 99999 },
        title: 'Svíčková',
        totals: { kcal: 600, fat_high: 20 },
        factor: null,
        food: null,
        flags: null,
        moment: { date, time },
      })
    ).key;
  });
  await go('/');
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  assert.match(await left(), /50 g tuku/);
  await button('Upravit').click();
  await page.getByText('Kolik gramů to bylo').waitFor();
  for (const n of ['protein', 'carbs', 'fiber']) await page.locator(`[id^=value-${n}-]`).fill('7');
  {
    const g = page.locator('[id^=item-grams-]');
    if ((await g.inputValue()) === '') await g.fill('300');
  }
  await button('Uložit').click();
  const n = await until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.equal(n.totals.fat_high, 20);
  await wipe();
  network.rule('POST', /troubles$/, 'refuse', 9);
  await go('/');
  await button('Jinak').click();
  await button('Potíže').click();
  await page.locator('dialog').getByRole('button', { name: 'dost' }).click();
  await page.getByLabel('Poznámka (nepovinná)').fill('břicho');
  await page.locator('dialog').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  await button('Upravit').click();
  await page.locator('#trouble-date').waitFor();
  assert.equal(await page.getByLabel('Poznámka (nepovinná)').inputValue(), 'břicho');
  assert.equal(await page.locator('dialog').getByRole('button', { name: 'dost' }).getAttribute('aria-pressed'), 'true');
  network.rules = [];
  await page.locator('dialog').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.equal((await api('GET', '/days/' + day())).troubles.length, 1));
  await until(async () => assert.ok(!/Nezapsalo/.test(await text('.day'))));
  network.rule('POST', /entries.analyse/, 'refuse', 9);
  await button('Jinak').click();
  await button('Napsat').first().click();
  await page.locator('#note').fill('rohlík');
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.match(await text('.day'), /Nezapsalo se/));
  await button('Smazat').click();
  await page.locator('dialog').getByRole('button', { name: 'Smazat' }).click();
  await until(async () => assert.ok(!/Nezapsalo/.test(await text('.day'))));
});

await test('a refused question goes back to its form', async () => {
  await go('/');
  network.rule('POST', /queries/, 'refuse', 9);
  await button('Jinak').click();
  await button('Napsat').last().click();
  await page.locator('#note').fill('smažený sýr?');
  await page.locator('.capture').getByRole('button', { name: 'Zjistit' }).click();
  await until(async () => assert.match(await text('.answer'), /nevezme/));
  assert.ok(!/Zkusit znovu/.test(await text('.answer')));
  network.rules = [];
  await button('Upravit').click();
  await page.locator('#note').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 'smažený sýr?');
  await page.locator('.capture').getByRole('button', { name: 'Zrušit' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Zahodit' }).click();
  await until(async () => assert.deepEqual(await jobs(), []));
});

await test('a copy whose original was deleted: only Smazat', async () => {
  const m = await addEntry(0, '00:05', 'breakfast', 'Kaše', [item('kaše', 300, 300, 9, 50, 5, 6)]);
  await go(`/zaznam/${day()}/${m.id}`);
  network.down = true;
  await button('Na jiné dny').click();
  await page.locator('.calendar button:not([disabled])').first().click();
  const day = await page.locator('.calendar button[aria-pressed="true"]').getAttribute('aria-label');
  await page.getByRole('dialog').getByRole('button', { name: 'Zapsat', exact: true }).click();
  await page.getByText('Zapíše se').waitFor();
  await api('DELETE', '/entries/' + m.id);
  network.down = false;
  await page.getByText('Nezapsalo se').waitFor({ timeout: 40000 });
  const copied = page.locator('.copied');
  assert.equal(await copied.getByRole('button', { name: 'Zkusit znovu' }).count(), 0);
  assert.equal(await copied.getByRole('button', { name: 'Smazat' }).count(), 1);
  const href = await copied.getByRole('link', { name: 'Ukázat' }).getAttribute('href');
  await go(href.slice(1));
  await page.locator('.queued').waitFor();
  assert.equal(await page.locator('.queued').getByRole('button').count(), 2);
  await page.locator('.queued').scrollIntoViewIfNeeded();
  await page.locator('.queued').getByRole('button', { name: 'Smazat' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Smazat' }).click();
  await until(async () => assert.equal(await page.locator('.queued').count(), 0));
});

await test('one refused for another reason keeps Upravit', async () => {
  await go('/');
  await page.evaluate(async () => {
    const q = await import('/js/queue.js');
    const { newKey } = await import('/js/key.js');
    await q.send({
      kind: 'again',
      source: { entry: 1 },
      title: 'Rok 2090',
      totals: { kcal: 1 },
      factor: null,
      moment: { date: new Date().toLocaleDateString('sv'), time: '99:99' },
    });
  });
  await page.locator('.queued').getByRole('button', { name: 'Upravit' }).waitFor();
});

await end();
