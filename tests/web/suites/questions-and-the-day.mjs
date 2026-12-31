// What an answer says about the rest of the day.

import assert from 'node:assert/strict';

import { day, now, untilTrue } from '../lib/time.mjs';
import { newKey, start } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  entries,
  questions,
  addMeal,
  addPhotoEntry,
  addQuestion,
  askedAbout,
  settled,
  go,
  fresh,
  button,
  link,
  dialogButton,
  openWords,
  text,
  reads,
  ask,
  eat,
  backToDay,
} = await start({ serviceWorkers: 'allow', analysisDelay: 0.2, beforeEach: 'startOver' });

await test('slow network: the remaining fat is right at once', async () => {
  await addMeal('Snídaně', 8, 'breakfast');
  await fresh();
  await ask('abc');
  await reads(/zbude|přes limit/);
  const before = await text('.impact');
  network.delay = 2500;
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor({ timeout: 20000 });
  const first = await text('.impact');
  const e = (await entries()).at(-1);
  const all = 8 + e.totals.fat_high;
  const left = 50 - all;
  await untilTrue(async () => !/se zjišťuje/.test(await text('.impact')), 9000);
  const now = await text('.impact');
  assert(/se zjišťuje/.test(first) || first === now, first);
  const n = Number(/(?:zbývá|limit|jsi)[^\d]*([\d,]+)/.exec(now)[1].replace(',', '.'));
  assert(Math.abs(n - Math.abs(left)) < 1.01, now);
  await button('Vrátit').click();
  await button('Dám si tohle').waitFor({ timeout: 20000 });
  const undone = await text('.impact');
  assert(/se zjišťuje/.test(undone) || undone === before, undone);
  await untilTrue(async () => (await text('.impact')) === before, 9000);
  await backToDay();
  await reads(/42/, '.left', 1500);
});

await test('a remembered answer says nothing about the day until it is checked', async () => {
  await ask('abc');
  await reads(/zbude|přes limit/);
  await addMeal('Oběd z jiného telefonu', 30);
  await fresh();
  network.delay = 2500;
  await page
    .locator('.meal-best,.meals .verdict,.answer-link')
    .first()
    .waitFor({ timeout: 2000 })
    .catch(() => {});
  const id = (await questions())[0].id;
  await page.goto(network.url + '/#/questions/' + id);
  await page.locator('.advice').waitFor();
  await settled();
  assert.match(await text('.impact'), /se zjišťuje/);
  assert.doesNotMatch(await text(), /zbude|zbývá \d/);
  await reads(/Počítám/, '#screen', 2500);
  await reads(/zbude|přes limit/);
  network.clear();
  network.down = true;
  await fresh().catch(() => {});
  await page.goto(network.url + '/#/questions/' + id);
  await reads(/Posouzení přijde se signálem|Naposledy posouzeno/);
  assert.match(await text('.impact'), /zjistit nejde/);
});

await test('missing fat and dishes on the phone: menu, detail and home say the same', async () => {
  await addMeal('Snídaně', 8, 'breakfast');
  await api('POST', '/entries', { key: newKey(), date: day(), time: '00:02', meal: 'dinner', title: '', items: [] }).catch(
    () => {},
  );
  await addPhotoEntry({ note: 'odmitni', date: day(), time: '00:03', meal: 'dinner' });
  await settled();
  await fresh();
  const h = await text('.left');
  await ask('listek');
  await reads(/Nejvýš|nejvýš/);
  await page.locator('.dish-row').first().click();
  const det = await text('.dish-detail:not([hidden]) .impact');
  assert.match(h, /nejvýš/i);
  assert.match(det, /nejvýš|přes/);
  network.down = true;
  await eat('celá porce');
  await reads(/až bude signál/);
  await backToDay();
  await reads(/až bude signál|Čeká/);
  const h2 = await text('.left');
  assert.notEqual(h2, h);
  network.clear();
  const n = (await entries()).length;
  await page.evaluate(() => dispatchEvent(new Event('online')));
  await untilTrue(async () => (await entries()).length === n + 1);
});

await test('what the same meal already has', async () => {
  await ask('abc');
  const q = (await questions())[0];
  const meal = q.diet.meal_so_far.meal;
  await addMeal('Dřív', 14, meal, { time: now() });
  await fresh();
  const id = q.id;
  await page.goto(network.url + '/#/questions/' + id);
  await settled();
  const s = await text();
  // The verdict has the sum already, so under it is only what is left.
  assert.match(s, /Na [a-zěíč]+ zbývá 1 g\./);
  await fresh();
  await ask('listek');
  assert.match(await text(), /14 g/);
});

await test('a dish without fat after a full meal: only that nothing is left', async () => {
  const { id, diet } = await askedAbout((dish) => dish.totals.fat_high <= 1);
  await addMeal('Dřív', 22, diet.meal_so_far.meal, { time: now() });
  const [dish] = (await api('GET', `/queries/${id}`)).dishes;
  assert.equal(dish.verdict.level, 'ok');
  await go(`/questions/${id}`);
  await reads(/Na [a-zěíč]+ už nezbývá nic/);
});

await test('a part shows what was written; the advised part is offered', async () => {
  let n = 'a';
  for (;;) {
    await ask(n);
    const v = (await questions())[0].dishes[0];
    if (v.verdict.portion && v.verdict.portion !== 0.5 && v.tip) break;
    n += 'a';
    await backToDay();
    if (n.length > 28) throw new Error('no such dish');
  }
  const d = (await questions())[0].dishes[0];
  await button('Dám si tohle').click();
  const names = await page.locator('dialog .portions button').allInnerTexts();
  assert(names.length >= 4);
  const map = { 0.25: '¼', 0.33: '⅓', 0.5: '½', 0.67: '⅔', 0.66: '⅔', 0.75: '¾' };
  assert(names.includes(map[d.verdict.portion]), `${d.verdict.portion} ${names}`);
  await page.locator('dialog .portions button', { hasText: map[d.verdict.portion] }).click();
  await page.getByText('Zapsáno dnes').waitFor();
  const s = await text();
  assert.doesNotMatch(s, /Lehčí varianta/);
  await link('Upravit').click();
  await page.locator('.portions button[aria-pressed=true]').waitFor();
  assert.equal(await page.locator('.portions button[aria-pressed=true]').innerText(), map[d.verdict.portion]);
});

await test('history keeps its length and place', async () => {
  for (let i = 0; i < 30; i++) {
    await addQuestion('dotaz ' + 'x'.repeat(i % 16));
  }
  await page.goto(network.url + '/#/questions');
  await button('Starší dotazy').click();
  await page.locator('.past').nth(25).waitFor();
  await page.locator('.past').nth(25).scrollIntoViewIfNeeded();
  await settled();
  const y = await page.evaluate(() => scrollY);
  await page.locator('.past').nth(25).click();
  await page.locator('.advice').waitFor();
  await page.goBack();
  await page.locator('.past').nth(25).waitFor();
  await settled();
  const z = await page.evaluate(() => scrollY);
  assert(Math.abs(y - z) < 60);
});

await test('the row on the day says the verdict and it is announced', async () => {
  await ask('abc', { isAwaited: false });
  await page.locator('.answer').waitFor();
  await backToDay();
  await untilTrue(async () => /Odpověď na dotaz|:/.test(await page.locator('#announced').textContent()));
  await page.locator('.meals .verdict, .verdict.short').first().waitFor();
  assert.doesNotMatch(await text(), /Odpověď je tady/);
});

await test('later it is a deletion that asks', async () => {
  await ask('abc');
  await eat('celá porce');
  await page.getByText('Zapsáno dnes').waitFor();
  await button('Vrátit').waitFor();
  await backToDay();
  const id = (await questions())[0].id;
  await page.goto(network.url + '/#/questions/' + id);
  await page.getByText('Zapsáno dnes').waitFor();
  assert.equal(await button('Vrátit').count(), 0);
  await page.locator('.written').getByRole('button', { name: 'Smazat' }).click();
  await page.locator('dialog').getByText('Smazat z jídelníčku?').waitFor();
  await dialogButton('Smazat').click();
  await button('Dám si tohle').waitFor();
  assert.equal((await entries()).length, 0);
});

await test('what 0.1.0 remembered goes over to its owner', async () => {
  await addMeal('Oběd', 9);
  await fresh();
  await settled();
  await page.evaluate(() => {
    for (const k of Object.keys(localStorage)) {
      const m = /^food\.\d+\.(day|strip|portions|chosen)$/.exec(k);
      if (m) {
        localStorage['food.' + m[1]] = localStorage[k];
        localStorage.removeItem(k);
      }
    }
  });
  const old = await page.evaluate(() => Object.keys(localStorage));
  network.down = true;
  await page.reload();
  await page.locator('.meal').waitFor({ timeout: 6000 });
  const now = await page.evaluate(() => Object.keys(localStorage));
  assert(old.includes('food.day'));
  assert(!now.includes('food.day'));
});

await test('midnight on the way back to the day', async () => {
  await addMeal('Oběd', 9);
  const q = await context.newPage();
  await q.clock.install();
  await fresh(q);
  await q.locator('.meal').waitFor();
  await q.goto(network.url + '/#/questions');
  await q.locator('.history').waitFor();
  const n = new Date(Date.now() + 864e5);
  n.setHours(0, 1, 0, 0);
  await q.clock.setSystemTime(n);
  await link(/^Zpět/, q).click();
  await q.locator('.left').waitFor();
  const s = (await q.locator('#screen').innerText()).replace(/\s+/g, ' ');
  assert.match(s, new RegExp(`Dnes \\S+ ${n.getDate()}\\.`));
  await untilTrue(async () => (await q.locator('.meal').count()) === 0, 6000);
  await q.close();
});

await test('who leaves a question just when it gets to the server is not brought back to it', async () => {
  await fresh();
  // The address changes at once, the page gets to know a moment later: meanwhile the question gets its number.
  await page.evaluate(async () => {
    const { queue } = await import('/js/queue.js');
    queue.addEventListener('sent', () => { window.left = document.querySelector('.answer') !== null; location.hash = '#/'; }, { once: true });
  });
  network.delay = 1000;
  await openWords('Můžu tohle?', 'abc');
  await button('Zjistit', { exact: true }).click();
  await page.waitForFunction(() => window.left !== undefined);
  network.delay = 0;
  assert.ok(await page.evaluate(() => window.left), 'it was left from the screen of the question');
  await page.locator('.meals a[href^="#/questions/"]').waitFor({ timeout: 5000 });
  assert.equal(await page.evaluate(() => location.hash), '#/');
});

await end();
