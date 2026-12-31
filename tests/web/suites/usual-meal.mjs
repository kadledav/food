// "Jako obvykle": what is nearly always eaten at this time stands on today.
// The suites live at 13 something, so it is a lunch.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const {
  page, network, test, end, api, entries, addEntry, settled, fresh, startOver, button, dialogButton, text, reads, noDialog, online, setHidden,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const row = page.locator('.usual');
/** The same lunch on so many of the last days. */
const usual = async (title, { times = 4, fat = 4, flags = [], from = 1, more = {} } = {}) => {
  const made = [];
  for (let ago = from; ago < from + times; ago++) made.push(await addEntry(-ago, '12:10', 'lunch', title, [item(title.toLowerCase(), 300, 420, 20, 50, fat, fat + 1)], flags));
  for (const { id, revision, date, time, meal, items } of more.unknown ? made : []) await api('PUT', `/entries/${id}`, { revision, date, time, meal, title, flags, items, unknown: more.unknown });
  return made;
};
const isNotOffered = async () => {
  await settled();
  await sleep(300);
  assert.equal(await row.count(), 0);
};

await test('one tap writes it, once also after two quick taps, and it can be taken back', async () => {
  await usual('Čočka na kyselo');
  await fresh();
  await row.waitFor();
  assert.equal(await text('.usual'), 'Jako obvykle | Čočka na kyselo | 5 g tuku, 420 kcal | Zapsat');
  assert.equal(await page.locator('.quiet-link').count(), 0, 'never with "Co si dát"');
  assert.deepEqual(await entries(), [], 'nothing writes itself');
  await button('Zapsat Čočka na kyselo').dblclick();
  await page.locator('.just-written .written').waitFor();
  await settled();
  await isNotOffered();
  const [lunch, ...others] = await entries();
  assert.deepEqual([lunch.title, lunch.meal, others.length], ['Čočka na kyselo', 'lunch', 0]);
  await button(/^Vrátit/).click();
  await row.waitFor();
  await until(async () => assert.deepEqual(await entries(), []));
});

await test('it stands above what was eaten today, on the screen without scrolling', async () => {
  await usual('Čočka na kyselo');
  await addEntry(0, '00:05', 'breakfast', 'Ovesná kaše s malinami', [item('kaše', 300, 280, 10, 40, 5, 5)]);
  await addEntry(0, '00:10', 'morning_snack', 'Jablko', [item('jablko', 150, 80, 0, 19, 0, 0)]);
  await addEntry(0, '00:15', 'afternoon_snack', 'Bílý jogurt', [item('jogurt', 150, 95, 6, 8, 4, 5)]);
  await fresh();
  await row.waitFor();
  // The phone knows by now what is usual, as on any other day.
  await fresh();
  await row.waitFor();
  const [offered, eaten] = [await row.boundingBox(), await page.locator('.meals').first().boundingBox()];
  assert.ok(offered.y + offered.height <= eaten.y, 'above the meals');
  // Under it is the bar of ways to write.
  assert.ok(offered.y + offered.height <= await page.evaluate(() => innerHeight - 90), 'to be seen at once');
  if (process.env.FOOD_SHOTS) await page.screenshot({ path: `${process.env.FOOD_SHOTS}/jako-obvykle.png` });
});

await test('it does not push the meals away from under a finger: later it comes under them', async () => {
  await usual('Čočka na kyselo');
  const lunch = await addEntry(0, '00:20', 'lunch', 'Rizoto', [item('rizoto', 300, 420, 20, 50, 4)]);
  await addEntry(0, '00:25', 'morning_snack', 'Jablko', [item('jablko', 150, 80, 0, 19, 0, 0)]);
  await fresh();
  await isNotOffered();
  const top = () => page.locator('.meals').evaluate((meals) => meals.getBoundingClientRect().top + scrollY);
  const before = await top();
  await setHidden(true);
  await api('DELETE', `/entries/${lunch.id}`);
  await setHidden(false);
  await row.waitFor();
  assert.equal(await top(), before);
  assert.ok((await row.boundingBox()).y > (await page.locator('.meals').boundingBox()).y);
  // When the app comes back again, it is above them at once.
  await setHidden(true);
  await setHidden(false);
  assert.ok((await row.boundingBox()).y < (await page.locator('.meals').boundingBox()).y);
});

await test('three times in 30 days are not enough, nor at another meal', async () => {
  await usual('Rizoto', { times: 3 });
  await usual('Rizoto', { times: 1, from: 35 });
  for (const ago of [1, 2, 3, 4, 5]) await addEntry(-ago, '07:30', 'breakfast', 'Kaše', [item('kaše', 300, 300, 10, 50, 4)]);
  await fresh();
  await isNotOffered();
  await addEntry(-8, '12:10', 'lunch', 'Rizoto', [item('rizoto', 300, 420, 20, 50, 4)]);
  await fresh();
  await row.waitFor();
  assert.match(await text('.usual'), /Rizoto/);
});

await test('something written at this meal: no row, then "Co si dát" may stand there', async () => {
  await usual('Rizoto');
  await fresh();
  await row.waitFor();
  await addEntry(0, '11:30', 'lunch', 'Polévka', [item('polévka', 300, 120, 5, 18, 2)]);
  await fresh();
  await isNotOffered();
});

await test('troubles after it: it is not offered', async () => {
  const lunches = await usual('Guláš');
  await fresh();
  await row.waitFor();
  for (const { id } of lunches.slice(0, 2)) await api('POST', `/entries/${id}/trouble`, {});
  await fresh();
  await isNotOffered();
});

await test('over the limit: the degree in the row, the tap only shows it', async () => {
  await usual('Smažený řízek', { fat: 24, flags: ['fried'] });
  await fresh();
  await reads(/Smažený řízek \| 25 g tuku.* \| Radši ne.* \| Ukázat/, '.usual');
  await button('Ukázat Smažený řízek').click();
  await reads(/Radši ne \| .*25 g tuku/, 'dialog');
  assert.deepEqual(await entries(), []);
  await dialogButton('Zrušit').click();
  await noDialog();
  assert.deepEqual(await entries(), []);
  await button('Ukázat Smažený řízek').click();
  await dialogButton('Zapsat').click();
  await page.locator('.just-written .written').waitFor();
  await until(async () => assert.equal((await entries()).length, 1));
});

await test('over what is left today: careful, shown first', async () => {
  await usual('Těstoviny', { fat: 10 });
  await addEntry(0, '07:00', 'breakfast', 'Koláč', [item('koláč', 300, 900, 10, 90, 42, 42)]);
  await fresh();
  await reads(/Těstoviny \| 11 g tuku.* \| Opatrně.* \| Ukázat/, '.usual');
});

await test('fat added without a signal counts too: shown first, not written by one tap', async () => {
  await usual('Těstoviny', { fat: 10 });
  const { id } = await addEntry(0, '07:00', 'breakfast', 'Koláč', [item('koláč', 200, 600, 10, 60, 32, 32)]);
  await fresh();
  await button('Zapsat Těstoviny').waitFor();
  await page.evaluate((hash) => { location.hash = hash; }, `#/entries/${day()}/${id}`);
  await button(/^Tuk navíc/).waitFor();
  network.down = true;
  await button(/^Tuk navíc/).click();
  await button('Lžíce 10 g').click();
  await page.evaluate(() => { location.hash = '#/'; });
  await button('Ukázat Těstoviny').waitFor();
  network.down = false;
  await online();
});

await test('something unknown in it: never fine, shown first', async () => {
  await usual('Salát', { fat: 1, more: { unknown: ['zálivka'] } });
  await fresh();
  await reads(/Salát \| nejméně 2 g tuku.* \| Opatrně.* \| Ukázat/, '.usual');
  await button('Ukázat Salát').click();
  await reads(/Nezapočítané: zálivka/, 'dialog');
});

await test('an own meal that does not fit opens its screen, the way back is today', async () => {
  await usual('Pizza', { fat: 24 });
  const { meals: [{ entry_id: id }] } = await api('GET', '/recent');
  await api('POST', '/meals', { key: newKey(), entry_id: id });
  await fresh();
  await button('Ukázat Pizza').click();
  await page.waitForURL(/meals\/\d+\/portion\/today$/);
  await reads(/Radši ne/, '.helping');
  await page.getByRole('link', { name: 'Zpět' }).click();
  await row.waitFor();
  assert.deepEqual(await entries(), []);
});

await test('without a signal: offered after a start too, written once when it comes back', async () => {
  await usual('Čočka na kyselo');
  await fresh();
  await row.waitFor();
  network.down = true;
  await page.reload();
  await row.waitFor();
  await button('Zapsat Čočka na kyselo').click();
  await reads(/Zapíše se později/, '.just-written');
  assert.equal(await row.count(), 0);
  await page.reload();
  await page.locator('.queued, .counting').first().waitFor();
  await sleep(300);
  assert.equal(await row.count(), 0, 'it waits in the phone, so it is written');
  network.down = false;
  await online();
  await until(async () => assert.deepEqual((await entries()).map(({ title }) => title), ['Čočka na kyselo']));
  await settled();
  assert.equal(await row.count(), 0);
});

await test('without a signal in the morning, when the phone knows only yesterday', async () => {
  await usual('Čočka na kyselo');
  await fresh();
  await row.waitFor();
  await page.goto('about:blank');
  network.down = true;
  await page.goto(`${network.url}/#/x`);
  await page.evaluate(() => { for (const name of Object.keys(localStorage)) if (name.endsWith('.day')) localStorage.removeItem(name); });
  await page.reload();
  await row.waitFor();
  assert.match(await text('.usual'), /Zapsat$/);
});

await test('a lost answer writes it once', async () => {
  await usual('Čočka na kyselo');
  await fresh();
  network.rule('POST', /copy/, 'lose');
  await button('Zapsat Čočka na kyselo').click();
  await until(async () => assert.equal((await entries()).length, 1));
  await sleep(4000);
  await settled();
  assert.equal((await entries()).length, 1);
  assert.equal(await row.count(), 0);
});

await test('the line about what was written does not stand over how it suits', async () => {
  await usual('Čočka na kyselo', { from: 1, times: 4 });
  const covered = () => page.evaluate(() => {
    const [row, line] = ['[data-focus^=entry-]', '.just-written .written'].map((one) => document.querySelector(one).getBoundingClientRect());
    return row.bottom > line.top || row.top < 0;
  });
  try {
    for (const height of [600, 660, 720, 780, 874]) {
      await page.setViewportSize({ width: 402, height });
      await fresh();
      await button('Zapsat Čočka na kyselo').click();
      await page.locator('[data-focus^=entry-] .verdict').waitFor();
      await settled();
      assert.equal(await covered(), false, `${height} points`);
      // From then on the page belongs to the person.
      await page.evaluate(() => { dispatchEvent(new Event('pointerdown')); scrollTo(0, 0); });
      await online();
      await settled();
      assert.equal(await page.evaluate(() => scrollY), 0);
      await api('DELETE', `/entries/${(await entries())[0].id}`);
    }
  } finally {
    await page.setViewportSize({ width: 402, height: 874 });
  }
});

await end();
