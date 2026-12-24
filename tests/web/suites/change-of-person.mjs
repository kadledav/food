// What waits in the phone belongs to the person who wrote it.

import assert from 'node:assert/strict';

import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { start, item, PASSWORD } from '../lib/world.mjs';

const {
  context,
  page,
  network,
  test,
  end,
  api,
  entries,
  questions,
  addEntry,
  addMeal,
  wipe,
  settled,
  go,
  fresh,
  startOver,
  button,
  text,
  reads,
  openProduct,
  ask,
  eat,
  logIn,
  logInFirstTime,
} = await start({ serviceWorkers: 'allow' });

const login = async (name, isFirst) => {
  await (isFirst ? logInFirstTime : logIn)(name);
  await page.locator('.left').waitFor();
};
const askWithoutWaiting = (note) => ask(note, { isAwaited: false });
await api('POST', '/users', { name: 'petr', password: PASSWORD, role: 'user' });
const one = await addEntry(0, '00:01', 'breakfast', 'Kuře s rýží', [
  item('kuře', 150, 200, 40, 0, 3, 6),
  item('rýže', 180, 235, 5, 50, 1, 2),
]);

await test('a mark, a correction and a trouble wait for their owner', async () => {
  await go(`/zaznam/${day()}/${one.id}`);
  network.down = true;
  await button('Nesedlo mi to').click();
  await button('hodně').click();
  await page.getByLabel('Napiš, co je jinak').fill('bylo to na másle');
  await button('Opravit větou').click();
  await page.getByText('Čeká na signál').first().waitFor();
  await go('/');
  await button('Jinak').click();
  await button('Potíže', { exact: true }).click();
  await page.getByLabel('Poznámka (nepovinná)').fill('jen moje');
  await button('Zapsat', { exact: true }).click();
  await page.locator('.just-written').waitFor();
  await settled();
  network.down = false;
  network.rule('POST', /\/(trouble|troubles|analyse)$/, 'hold', 99);
  await go('/nastaveni');
  await button('Odhlásit').click();
  await settled();
  const d = page.locator('dialog');
  await d.getByRole('button', { name: 'Odhlásit' }).click();
  await page.locator('#username').waitFor();
});

await test('the next person sees and sends nothing of it', async () => {
  const n = network.seen.length;
  await login('petr', true);
  await sleep(6000);
  const x = await page.locator('main').innerText();
  assert.ok(!/Potíže|jen moje|másle|Kuře/.test(x), x);
  assert.equal(network.seen.slice(n).filter((s) => /POST .*(trouble|analyse)/.test(s)).length, 0);
  const d = await api('GET', '/days/' + day());
  assert.equal(d.entries.length + d.troubles.length, 0);
  await go('/prehled');
  await page.getByText('Zatím nic nevyčnívá.').waitFor();
  await go('/potraviny');
  assert.equal(await page.getByText('Zapamatované opravy').isVisible(), false);
  await go('/nastaveni');
  await button('Odhlásit').click();
  await page.locator('#username').waitFor();
});

await test('back at the owner all of it is sent once', async () => {
  await login('eva');
  await until(async () => {
    const e = await api('GET', '/entries/' + one.id);
    assert.equal(e.trouble?.strength, 3);
    assert.equal(e.items.length, 3);
    assert.equal((await api('GET', '/days/' + day())).troubles.length, 1);
  }, 40000);
  await sleep(3000);
  assert.equal((await api('GET', '/days/' + day())).troubles.length, 1);
  assert.equal((await api('GET', '/entries/' + one.id)).items.length, 3);
  assert.equal(await page.evaluate(async () => (await (await import('/js/device.js')).storedJobs()).length), 0);
});

const DAY = /^\/api\/days\//;
const EAT = /\/eat$/;
const logOver = async (name) => {
  await api('POST', '/logout');
  await api('POST', '/login', { name, password: PASSWORD });
};

await startOver();

await test('two tabs: the other one logs in somebody else', async () => {
  const u = await api('POST', '/users', { name: 'jan' + Date.now(), password: PASSWORD, role: 'user' });
  await ask('abc');
  const q = await context.newPage();
  await q.goto(network.url + '/#/nastaveni');
  await button('Odhlásit', {}, q).waitFor();
  network.down = true;
  await eat('celá porce');
  await reads(/až bude signál/);
  network.down = false;
  network.rule('POST', EAT, 'cut', 99);
  await button('Odhlásit', {}, q).click();
  const d = q.locator('dialog');
  if (await d.count()) await d.getByRole('button', { name: 'Odhlásit' }).click();
  await q.getByLabel('Jméno').fill(u.name);
  await q.getByLabel('Heslo').fill(PASSWORD);
  await button('Přihlásit', {}, q).click();
  await button('Pokračovat', {}, q).click();
  await q.locator('.left,.day').first().waitFor();
  network.clear();
  await untilTrue(async () => !/abc|Svíčk|Kuřecí|Dám si/.test(await text()), 12000);
  await sleep(4500);
  const day = await api('GET', '/days/' + day());
  assert.equal(day.entries.length, 0, 'jan has it');
  assert.doesNotMatch(await page.evaluate(() => JSON.stringify(localStorage)), /abc|"eva"/);
  await api('POST', '/logout');
  await api('POST', '/login', { name: 'eva', password: PASSWORD });
  await fresh();
  await untilTrue(async () => (await entries()).length === 1, 15000);
  await settled();
  await q.close();
});

await startOver();

await test('login changed behind the back: nothing goes to the other one', async () => {
  const u = await api('POST', '/users', { name: 'petr' + Date.now(), password: PASSWORD, role: 'user' });
  await ask('abc');
  await api('POST', '/logout');
  await api('POST', '/login', { name: u.name, password: PASSWORD });
  await eat('celá porce');
  await untilTrue(async () => /Hlídat tuk/.test(await page.locator('body').innerText()), 12000);
  assert.equal((await entries()).length, 0);
  assert.equal((await questions()).length, 0);
  await api('POST', '/logout');
  await api('POST', '/login', { name: 'eva', password: PASSWORD });
  await fresh();
  await untilTrue(async () => (await entries()).length === 1, 15000);
});

await startOver();

await test('an answer that comes after a logout stays nowhere', async () => {
  network.rule('GET', DAY, 'slow', 2, 2500);
  network.rule('GET', /^\/api\/queries\/\d+/, 'slow', 3, 2500);
  await addMeal('Tajný oběd', 9);
  await ask('abc', { isAwaited: false });
  await settled();
  await api('POST', '/logout');
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
  await page.getByLabel('Jméno').waitFor({ timeout: 20000 });
  await sleep(3500);
  assert.doesNotMatch(await page.evaluate(() => JSON.stringify(localStorage)), /abc|Tajný/);
  await api('POST', '/login', { name: 'eva', password: PASSWORD });
});

await startOver();

await test('questions: another person sees nothing of them', async () => {
  await api('POST', '/users', { name: 'jan' + Date.now(), password: PASSWORD, role: 'user' }).then(async (u) => {
    await askWithoutWaiting('listek');
    await page.locator('.dishes').waitFor();
    const id = (await questions())[0].id;
    await context.setOffline(true);
    await page.goto(network.url + '/#/');
    await askWithoutWaiting('tajny dotaz');
    await page.getByText('Čeká na signál').waitFor();
    await page.goto(network.url + '/#/nastaveni').catch(() => {});
    await context.setOffline(false);
    await page.route('**/api/queries?*', (r) => r.abort());
    await page.reload();
    await button('Odhlásit').click();
    const box = page.locator('dialog');
    if (await box.count()) {
      await box.getByRole('button', { name: 'Odhlásit' }).click();
    }
    await page.getByLabel('Jméno').waitFor();
    assert.equal(await page.evaluate(() => localStorage.length), 0);
    await page.getByLabel('Jméno').fill(u.name);
    await page.getByLabel('Heslo').fill(PASSWORD);
    await button('Přihlásit').click();
    await page.getByText('Hlídat tuk?').waitFor();
    await button('Pokračovat').click();
    await page.locator('.day').waitFor();
    await page.unrouteAll();
    await sleep(1500);
    assert.equal(await page.locator('.meal').count(), 0);
    assert.equal((await questions()).length, 0);
    await page.goto(network.url + '/#/dotaz/' + id);
    await page.getByText('Nejde to načíst').waitFor();
    await page.goto(network.url + '/#/dotazy');
    await page.getByText('Zatím žádný').waitFor();
    await api('POST', '/logout');
    await api('POST', '/login', { name: 'eva', password: PASSWORD });
    await page.goto(network.url + '/#/');
    await page.reload();
    await untilTrue(async () => (await questions()).some((q) => q.analysis.note === 'tajny dotaz'), 20000);
  });
});

await startOver();

await test('a job never goes out for somebody else', async () => {
  await wipe();
  const u = await api('POST', '/users', { name: 'petr' + Date.now(), password: PASSWORD, role: 'user' });
  const id = u.id ?? 999;
  const seen = network.seen.length;
  assert.equal(
    await page.evaluate(async (id) => {
      const api = await import('/js/api.js');
      try {
        await api.addEntry({ key: 'x' }, { user: id });
        return 'sent';
      } catch (e) {
        return e.constructor.name;
      }
    }, id),
    'OtherUser',
  );
  assert.ok(!network.seen.slice(seen).some((s) => /POST.*entries/.test(s)));
  await openProduct();
  await page.evaluate(() => {
    const s = IDBObjectStore.prototype,
      g = s.get,
      d = Object.getOwnPropertyDescriptor(IDBRequest.prototype, 'onsuccess');
    s.get = function (k) {
      const r = g.call(this, k);
      Object.defineProperty(r, 'onsuccess', {
        set(f) {
          d.set.call(r, (e) => setTimeout(() => f(e), 900));
        },
      });
      return r;
    };
  });
  const n = network.seen.length;
  await button('Zapsat').click();
  await settled();
  await page.evaluate(async (id) => {
    const [api, q] = [await import('/js/api.js'), await import('/js/queue.js')];
    api.actFor(id);
    await q.startSending(id);
  }, id);
  await sleep(2500);
  assert.ok(!network.seen.slice(n).some((s) => /POST.*entries$/.test(s)), network.seen.slice(n).join());
  assert.equal((await entries()).length, 0);
  await fresh();
  await until(async () => assert.equal((await entries()).length, 1), 20000);
  await wipe();
});

await end();
