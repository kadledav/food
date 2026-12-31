// What the day says at first sight: the overview of what was eaten against the
// goal, the values of each meal and the energy of each sitting. What nobody
// knows is never a zero there.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, addEntry, addPhotoEntry, changeProfile, fresh, go, startOver, settled, button, text, reads, onAnotherPhone, online,
} = await start();

const PORRIDGE = item('kaše', 300, 400, 15, 60, 6, 8, 7);
const CHICKEN = item('kuře s rýží', 400, 500, 45, 55, 7, 9, 2);
const SOUP = item('polévka', 250, 120, 5, 12, 4, 6, 2);
const row = async (name) => (await page.locator('a.meal', { hasText: name }).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
const sitting = async (name) => (await page.locator('.meals h2', { hasText: name }).innerText()).replace(/\u00a0/g, ' ').replace(/\s*\n\s*/g, ' | ');
/** {name: [value, goal]} of the overview */
const overview = async () => Object.fromEntries(await page.locator('.eaten .values > div').evaluateAll((all) => all.map((one) => {
  const plain = (element) => element?.textContent.replace(/\u00a0/g, ' ') ?? null;
  const goal = one.querySelector('small, .eaten-goal');
  return [plain(one.querySelector('dt')), [plain(one.querySelector('dd')).slice(0, goal ? -plain(goal).length : undefined), plain(goal)]];
})));
const partly = () => api('POST', '/entries', { key: newKey(), date: day(), time: '12:20', meal: 'lunch', title: 'Polévka s něčím', items: [SOUP], unknown: ['něco'], flags: [] });
const eat = async () => {
  await addEntry(0, '08:00', 'breakfast', 'Ovesná kaše', [PORRIDGE]);
  await addPhotoEntry({ time: '12:05', meal: 'lunch', title: 'Kuře s rýží', hue: 90, items: [CHICKEN] });
};
/** Writes a meal of which only this phone knows. */
const writeHere = () => page.evaluate(async (date) => {
  await (await import('/js/queue.js')).send({ kind: 'meal', note: 'dva rohlíky', moment: { date, time: '12:25', meal: 'lunch' } });
}, day());

const { profile: plain } = await api('GET', '/profile');

await test('without a goal: what was eaten, and only the limit of fat', async () => {
  await eat();
  await fresh();
  assert.deepEqual(await overview(), { Energie: ['900 kcal3 766 kJ', null], Tuky: ['17 g', 'z 50 g'], Bílkoviny: ['60 g', null], Sacharidy: ['115 g', null], Vláknina: ['9 g', null] });
  assert.equal(await page.locator('.eaten .share').count(), 1);
});

await changeProfile({ height_cm: 178, birth_year: 1985, sex: 'male', activity: 'light', goal: 'keep', manual: { kcal: 2000, protein: 120, carbs: 230, fat: 50, fiber: 30 } });
await api('PUT', `/weights/${day()}`, { kg: 78, sure: true });

await test('with a goal: each value against it, energy in both units', async () => {
  await fresh();
  assert.deepEqual(await overview(), {
    Energie: ['900 kcal3 766 kJ', 'ze 2 000 kcal'], Tuky: ['17 g', 'z 50 g'], Bílkoviny: ['60 g', 'ze 120 g'], Sacharidy: ['115 g', 'ze 230 g'], Vláknina: ['9 g', 'ze 30 g'],
  });
  const shares = await page.locator('.eaten .share > i').evaluateAll((all) => all.map((one) => one.style.width));
  assert.deepEqual(shares, ['45%', '34%', '50%', '50%', '30%']);
  assert.equal(await text('.left-eaten'), 'Snědeno');
});

await test('a meal and a sitting say their values, and what the large number is', async () => {
  assert.match(await row('Kuře s rýží'), /\| 9 g \| tuku \| 12:05 \| 500 kcal, bílkoviny 45 g, sacharidy 55 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | 500 kcal, 9 z 15 g tuku');
  assert.equal(await sitting('Snídaně'), 'Snídaně | 400 kcal, 8 z 15 g tuku');
});

await test('the first meal is whole on the first screen of the iPhone it is made for', async () => {
  const [bottom, edge] = await page.evaluate(() => ['.meal', '.bar'].map((one) => document.querySelector(one).getBoundingClientRect()).map(({ top, bottom: end }, index) => (index ? top : end)));
  assert.ok(bottom < edge, `${bottom} of ${edge}`);
});

await test('a tap anywhere on the overview shows the whole table and hides it again', async () => {
  const table = page.getByRole('table', { name: 'Výživové hodnoty dne' });
  const more = page.locator('.eaten-more');
  assert.equal(await table.count(), 0);
  assert.equal(await more.getAttribute('aria-expanded'), 'false');
  const { x, y, width, height } = await page.locator('.eaten dd', { hasText: '115' }).boundingBox();
  await page.touchscreen.tap(x + width / 2, y + height / 2);
  await table.waitFor();
  assert.equal(await more.getAttribute('aria-expanded'), 'true');
  assert.match(await more.innerText(), /^Míň/);
  assert.match(await text('.day-nutrition'), /Energie\s3 766 kJ \/ 900 kcal/);
  // Not one more tap at once: the second half of a double tap does nothing in the app.
  await more.click();
  await table.waitFor({ state: 'hidden' });
  assert.match(await more.innerText(), /^Víc/);
  // From the keyboard too, and the focus stays on it.
  await more.press('Enter');
  await table.waitFor();
  assert.equal(await page.evaluate(() => document.activeElement.className), 'eaten-more');
  await more.press('Enter');
});

await test('something in a meal is not known: at least so much, there and in the sums', async () => {
  const { id } = await partly();
  await fresh();
  assert.match(await row('Polévka s něčím'), /aspoň 120 kcal, bílkoviny aspoň 5 g, sacharidy aspoň 12 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 620 kcal, 15 z 15 g tuku');
  assert.equal(await text('.left-eaten'), 'Snědeno aspoň');
  // Said once for the eyes, with each value for who listens.
  assert.deepEqual((await overview()).Bílkoviny, ['aspoň 65 g', 'ze 120 g']);
  assert.deepEqual((await overview()).Energie, ['aspoň 1 020 kcal4 268 kJ', 'ze 2 000 kcal']);
  await api('DELETE', `/entries/${id}`);
});

await test('a meal that waits in the phone and one that the server refused are in no sum, and it is said', async () => {
  await fresh();
  network.down = true;
  await writeHere();
  await until(async () => assert.equal(await text('.left-eaten'), 'Snědeno aspoň, jedno jídlo se ještě počítá'));
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 500 kcal, 9 z 15 g tuku');
  network.rule('POST', /^\/api\/entries/, 'refuse', 1);
  network.down = false;
  await online();
  await page.getByText('Nezapsalo se').waitFor();
  await until(async () => assert.equal(await text('.left-eaten'), 'Snědeno aspoň'));
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 500 kcal, 9 z 15 g tuku');
});

await test('when nothing is known yet no value is a zero, and when nothing was eaten all are', async () => {
  await startOver();
  assert.deepEqual((await overview()).Energie, ['0 kcal0 kJ', 'ze 2 000 kcal']);
  assert.equal(await button(/^Víc/).count(), 0, 'no table of nothing');
  network.down = true;
  await writeHere();
  await reads(/jedno jídlo se ještě počítá/, '.left-eaten');
  const unknown = { Energie: 'ze 2 000 kcal', Tuky: 'z 50 g', Bílkoviny: 'ze 120 g', Sacharidy: 'ze 230 g', Vláknina: 'ze 30 g' };
  assert.deepEqual(await overview(), Object.fromEntries(Object.entries(unknown).map(([name, goal]) => [name, ['neví se', goal]])));
  assert.equal(await text('.left-eaten'), 'Snědeno, jedno jídlo se ještě počítá');
  network.down = false;
  await startOver();
});

await test('without the diet the same is there and nothing about limits', async () => {
  await eat();
  await partly();
  await changeProfile({ diet: { enabled: false } });
  await go('/');
  await page.reload();
  await settled();
  assert.match(await text('.left'), /aspoň(?: \| )?1 020 kcal/);
  assert.deepEqual((await overview()).Tuky, ['aspoň 17 g', 'z 50 g']);
  assert.match(await row('Kuře s rýží'), /500 kcal \| 12:05 \| tuky 7 g, bílkoviny 45 g, sacharidy 55 g$/);
  assert.match(await row('Polévka s něčím'), /tuky aspoň 4 g, bílkoviny aspoň 5 g, sacharidy aspoň 12 g$/);
  assert.equal(await sitting('Oběd'), 'Oběd | zatím 620 kcal');
  assert.doesNotMatch(await text('.day'), /limit|z 15 g/);
  assert.equal(await page.locator('.day .over').count(), 0);
});

await test('it fits the smallest phone, also with twice as large text', async () => {
  for (const isDiet of [false, true]) {
    await changeProfile({ diet: { enabled: isDiet } });
    for (const isLarge of [false, true]) {
      await onAnotherPhone({ viewport: { width: 320, height: 568 }, serviceWorkers: 'block' }, async (q) => {
        await go('/', q);
        await button(/^Víc/, {}, q).click();
        await settled(q);
        const over = await q.evaluate(() => [...document.querySelectorAll('.day-top *, .meals *')].filter((one) => {
          const { left, right, width } = one.getBoundingClientRect();
          return width > 1 && !one.closest('svg') && (left < 0 || right > innerWidth + 0.5);
        }).map((one) => `${one.className} ${one.textContent}`));
        assert.deepEqual(over, [], `diet ${isDiet}, large ${isLarge}`);
        assert.equal(await q.evaluate(() => document.documentElement.scrollWidth), 320, `diet ${isDiet}, large ${isLarge}`);
      }, async (q) => {
        if (isLarge) await q.route('**/css/app.css', async (route) => {
          const answer = await route.fetch();
          await route.fulfill({ response: answer, body: (await answer.text()).replace('font-size: 106.25%', 'font-size: 200%').replace('font: -apple-system-body;', '') });
        });
      });
    }
  }
});

await changeProfile(plain);
await end();
