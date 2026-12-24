// Questions asked and dishes eaten without a signal.

import assert from 'node:assert/strict';

import { sleep, untilTrue } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  entries,
  questions,
  addQuestion,
  answered,
  settled,
  button,
  link,
  takePhoto,
  ask,
  eat,
} = await start({ serviceWorkers: 'allow', beforeEach: 'startOver' });

const answerRow = '.meal-question, .meal-best, .meals .verdict';
const takeQuestionPhoto = () => takePhoto('Můžu tohle?');
const send = () => button('Zjistit').click();
const askWithoutWaiting = (note) => ask(note, { isAwaited: false });

await test('question asked offline, reload, sent later with the time of asking', async () => {
  await context.setOffline(true);
  await takeQuestionPhoto();
  await page.getByLabel('Poznámka').fill('listek');
  await send();
  await page.getByText('Čeká na signál').waitFor();
  await page.reload();
  await page.getByText('Čeká na signál').waitFor();
  await link('Zpět na dnešek').click();
  await page.getByText('Čeká na signál').waitFor();
  await context.setOffline(false);
  await page.locator('.meal-question,.meal-best,.meals .verdict').waitFor({ timeout: 40000 });
  assert.equal((await questions()).length, 1);
  await page.locator('.meal-question,.meal-best,.meals .verdict').click();
  await page.locator('.dishes').waitFor();
  await link('Zpět na dnešek').click();
  await page.locator('.left').waitFor();
  await sleep(1200);
  assert.equal(await page.locator('.meal-question,.meal-best,.meals .verdict').count(), 0);
});

await test('last answers offline, history offline, eating offline and undo of it', async () => {
  await askWithoutWaiting('listek');
  await page.locator('.dishes').waitFor();
  await settled();
  await context.setOffline(true);
  await page.reload();
  await page.locator('.dishes').waitFor();
  await page.getByText('Bez signálu').waitFor();
  await page.locator('.dish-row').nth(1).click();
  await eat('dvě porce');
  await page.getByText('až bude signál').waitFor();
  await button('Vrátit').click();
  await page.locator('.written').waitFor({ state: 'detached' });
  await eat('porce a půl');
  await page.getByText('až bude signál').waitFor();
  await link('Zpět na dnešek').click();
  await page.getByText('Čeká na signál').waitFor();
  await page.goto(network.url + '/#/dotazy');
  await page.getByText('co telefon zná z minula').waitFor();
  await page.locator('.past').first().waitFor();
  await context.setOffline(false);
  const e = await untilTrue(async () => (await entries())[0], 40000);
  await sleep(1500);
  assert.equal((await entries()).length, 1);
  const q = (await questions())[0];
  const d = q.dishes.find((d) => d.entry_id === e.id);
  const x = (await entries())[0];
  assert(Math.abs(x.totals.kcal - d.totals.kcal * 1.5) < 2, `${x.totals.kcal} ${d.totals.kcal}`);
});

await test('question deleted elsewhere while the dish waits: still written once', async () => {
  await askWithoutWaiting('abc');
  await page.locator('.advice').waitFor();
  await context.setOffline(true);
  await eat('půlka porce');
  await page.getByText('až bude signál').waitFor();
  await api(
    'DELETE',
    '/queries/' +
      (await (async () => {
        await context.setOffline(false);
        await page.route('**/eat', (r) => r.abort());
        const q = await questions();
        return q[0].id;
      })()),
  );
  await page.unrouteAll();
  await untilTrue(async () => (await entries()).length === 1, 40000);
  await settled();
  assert.equal((await entries()).length, 1);
});

/** An answer with one dish that is judged as too fat. */
const badDish = async () => {
  for (let length = 0; length < 14; length++) {
    const question = await answered((await addQuestion(`jidlo${'x'.repeat(length)}`)).id);
    if (question.dishes.length === 1 && question.dishes[0].verdict.level === 'avoid') return question;
  }
  throw new Error('no bad dish');
};
const addQuestionId = async (note) => (await addQuestion(note)).id;

await test('a half of one dish: no verdict of the whole beside it', async () => {
  const q = await badDish(Array.from({ length: 14 }, (_, i) => 'jidlo' + 'x'.repeat(i)));
  await page.evaluate((x) => {
    location.hash = x;
  }, '#/dotaz/' + q.id);
  await page.locator('.advice-word').waitFor();
  await context.setOffline(true);
  await settled();
  await eat('půlka porce');
  await page.getByText('Zapíše se, až bude signál').waitFor();
  const x = await page.locator('.answer').innerText();
  assert.ok(!/Radši ne|limit na jídlo/.test(x), x);
  assert.match(x, /Verdikt pro tuhle porci přijde se signálem/);
  await context.setOffline(false);
  await page.locator('.advice-word').waitFor({ timeout: 40000 });
  assert.ok(!/přijde se signálem/.test(await page.locator('.answer').innerText()));
});

await test('the whole of one dish keeps the verdict', async () => {
  const q = await badDish(Array.from({ length: 14 }, (_, i) => 'jidlo' + 'x'.repeat(i)));
  await page.evaluate((x) => {
    location.hash = x;
  }, '#/dotaz/' + q.id);
  await page.locator('.advice-word').waitFor();
  await context.setOffline(true);
  await settled();
  await eat('celá porce');
  await page.getByText('Zapíše se, až bude signál').waitFor();
  assert.equal(await page.locator('.advice-word').count(), 1);
  await context.setOffline(false);
  await sleep(4000);
});

await test('a half of a dish of a menu: no verdict of the whole beside it', async () => {
  const id = await addQuestionId('dlouhy listek');
  await settled();
  await page.evaluate((x) => {
    location.hash = x;
  }, '#/dotaz/' + id);
  await page.locator('.dish-row').nth(3).click();
  await context.setOffline(true);
  await settled();
  await eat('půlka porce');
  await page.getByText('Zapíše se, až bude signál').waitFor();
  const li = page.locator('.dishes > li').nth(3);
  await li.scrollIntoViewIfNeeded();
  const x = await li.innerText();
  assert.match(x, /přijde se signálem/);
  assert.ok(!/Radši|Opatrně|V.pohodě|limit na jídlo/.test(x), x);
  await context.setOffline(false);
  await sleep(4000);
  assert.ok(!/přijde se signálem/.test(await li.innerText()));
});

await end();
