// A refused copy of a deleted meal: its values are kept, its grams are not known.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, entries, wipe, settled, go, leaveBy, fresh, button, link, text } = await start({
  beforeEach: 'startOver',
});

/** A copy of a meal that is gone, refused and opened in the editor. */
const refused = async (totals) => {
  network.rule('POST', /copy/, 'refuse', 9);
  await page.evaluate(
    async ([date, totals]) => {
      const queue = await import('/js/queue.js');
      await queue.send({
        kind: 'again',
        source: { entry: 999999 },
        title: 'Smazaný oběd',
        totals,
        factor: null,
        flags: [],
        moment: { date, time: '12:00', meal: 'lunch' },
      });
    },
    [day(), totals],
  );
  await page.locator('li', { hasText: 'Smazaný oběd' }).getByRole('button', { name: 'Upravit' }).click();
  await page.getByRole('heading', { name: 'Upravit jídlo' }).waitFor();
  await settled();
  network.clear();
};

const grams = () => page.locator('[id^=item-grams-]');

const value = (n) => page.locator(`[id^=value-${n}-]`);

const saved = () =>
  until(async () => {
    const l = await entries();
    assert.equal(l.length, 1);
    return l[0];
  });

const sum = () =>
  page
    .locator('.items-sum')
    .innerText()
    .then((x) => x.replace(/\u00a0/g, ' '));

await test('grams nobody knows: empty, needed, and the first ones change no value', async () => {
  await refused({ kcal: 700, fat_high: 20 });
  assert.equal(await grams().inputValue(), '');
  assert.ok(!/100 g/.test(await text()));
  assert.match(await sum(), /700 kcal, 20 g/);
  await value('protein').fill('40');
  await value('carbs').fill('90');
  await value('fiber').fill('5');
  assert.match(await sum(), /700 kcal, 20 g/);
  await button('Uložit').click();
  await page.getByText(/gramy zadej jako číslo/).waitFor();
  assert.equal((await entries()).length, 0);
  await grams().pressSequentially('420', { delay: 40 });
  assert.equal(await value('kcal').inputValue(), '700');
  assert.match(await sum(), /700 kcal, 20 g/);
  await grams().blur();
  assert.match(await sum(), /700 kcal, 20 g/);
  await button('Uložit').click();
  const e = await saved();
  assert.equal(e.items[0].grams, 420);
  assert.deepEqual([e.totals.kcal, e.totals.fat_high, e.totals.protein, e.totals.carbs, e.totals.fiber], [700, 20, 40, 90, 5]);
});

await test('grams first, saved without leaving the field', async () => {
  await refused({ kcal: 700, protein: 40, carbs: 90, fat: 18, fat_high: 20, fiber: 5 });
  await grams().pressSequentially('420', { delay: 40 });
  await grams().press('Enter');
  await settled();
  if (await button('Uložit').isVisible()) await button('Uložit').click();
  const e = await saved();
  assert.equal(e.items[0].grams, 420);
  assert.deepEqual([e.totals.kcal, e.totals.fat, e.totals.fat_high, e.totals.protein], [700, 18, 20, 40]);
});

await test('a slip in the grams, put right later, changes no value either; saved it is an ordinary meal', async () => {
  await refused({ kcal: 700, protein: 40, carbs: 90, fat: 20, fat_high: 20, fiber: 5 });
  await grams().pressSequentially('42');
  await grams().blur();
  assert.match(await sum(), /700 kcal, 20 g/);
  await button('Hodnoty').click();
  await value('fiber').fill('6');
  await value('fiber').blur();
  await grams().fill('420');
  await grams().blur();
  assert.match(await sum(), /700 kcal, 20 g/);
  assert.equal(await value('fat').inputValue(), '20');
  await leaveBy(button('Uložit'));
  const e = await saved();
  assert.deepEqual([e.items[0].grams, e.totals.kcal, e.totals.fat_high, e.totals.fiber], [420, 700, 20, 6]);
  await go(`/zaznam/${day()}/${e.id}/upravit`);
  if (!(await grams().count())) {
    await go(`/zaznam/${day()}/${e.id}`);
    await link(/Upravit/)
      .or(button(/Upravit/))
      .first()
      .click();
  }
  await grams().waitFor();
  await grams().fill('210');
  assert.match(await sum(), /350 kcal, 10 g/);
  await go('/');
  if (await page.locator('dialog[open]').count()) {
    await page.locator('dialog').last().getByRole('button').last().click();
    // The form goes one step back in the history, which must not meet the start of the next test.
    await page.locator('.left').waitFor();
    await settled();
  }
});

await test('a refused copy of a deleted meal keeps all that is known', async () => {
  for (const [totals, known] of [
    [{ kcal: 320, protein: 12, carbs: 41, fat: 9, fat_high: 11, fiber: 6 }, true],
    [{ kcal: 320, fat_high: 11 }, false],
  ]) {
    await fresh();
    network.rule('POST', /copy/, 'refuse', 9);
    await page.evaluate(
      async ([date, totals]) => {
        const q = await import('/js/queue.js');
        await q.send({
          kind: 'again',
          source: { entry: 999999 },
          title: 'Smazané',
          totals,
          factor: null,
          flags: [],
          moment: { date, time: '09:00', meal: 'morning_snack' },
        });
      },
      [day(), totals],
    );
    const row = page.locator('li', { hasText: 'Smazané' });
    await row.getByRole('button', { name: 'Upravit' }).click();
    await page.getByRole('heading', { name: 'Upravit jídlo' }).waitFor();
    if (known) await button('Hodnoty').click();
    await settled();
    const v = Object.fromEntries(
      await page.locator('.items-edit .pair input').evaluateAll((l) => l.map((i) => [i.id.split('-')[1], i.value])),
    );
    network.clear();
    if (known) assert.deepEqual(v, { kcal: '320', fat: '9', protein: '12', carbs: '41', fiber: '6', saturated_fat: '', sugars: '', salt: '' });
    else {
      assert.equal(v.protein, '');
      assert.equal(v.carbs, '');
      assert.equal(v.fiber, '');
      await button('Uložit').click();
      await page.getByText(/gramy zadej/).waitFor();
      await page.locator('[id^=item-grams-]').fill('300');
      await button('Uložit').click();
      await page.getByText(/sacharidy zadej/).waitFor();
      assert.equal((await entries()).length, 0);
      for (const n of ['protein', 'carbs', 'fiber']) await page.locator(`[id^=value-${n}-]`).fill('7');
    }
    const grams = page.locator('[id^=item-grams-]');
    if ((await grams.inputValue()) === '') await grams.fill('300');
    await leaveBy(button('Uložit'));
    const e = await until(async () => {
      const l = await entries();
      assert.equal(l.length, 1);
      return l[0];
    });
    assert.equal(e.totals.protein, known ? 12 : 7);
    assert.equal(e.totals.fat_high, 11);
    assert.equal(e.totals.fat, known ? 9 : 11);
    await wipe();
  }
});

await end();
