// The phone has lost files of its version, and the server has another one: a
// deployment, or a return to the version before. Two versions never mix.

import assert from 'node:assert/strict';

import { meddler, moduleMeddler, otherVersion, otherWithTheSamePage, running, stored } from '../lib/other-version.mjs';
import { lose, MODULE, startStarting } from '../lib/starting.mjs';
import { sleep, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const world = await start({ serviceWorkers: 'allow' });
const { network, end } = world;
const { testNew } = await startStarting(world);

const FILES = /^\/(?!api\/)/;
const SERVED = { usual: null, other: otherVersion };
const whole = (version) => ({ page: version, main: version });

const opened = async ({ page, open, runs, kept }, version) => {
  network.rewrite = SERVED[version];
  await open();
  await runs();
  await kept();
  assert.deepEqual(await running(page), whole(version));
  assert.deepEqual(await stored(page), { [version]: [version] });
};

for (const [mine, server] of [['usual', 'other'], ['other', 'usual']]) {
  await testNew(`one module of the ${mine} version is lost, the server has the ${server} one: said, and Zkusit znovu brings the new one whole`, async (phone) => {
    const { page, open, runs, fails, retry } = phone;
    await opened(phone, mine);
    await lose(page, [MODULE]);
    network.rewrite = SERVED[server];
    // The new worker does not get through yet.
    network.rule('GET', /^\/sw\.js/, 'cut', 99);
    await open();
    await fails();
    assert.deepEqual(await stored(page), { [mine]: [mine] });
    await retry();
    await runs();
    assert.deepEqual(await running(page), whole(server));
    assert.ok(!Object.values(await stored(page)).flat().includes(server));
    // Now the new worker comes too.
    network.clear();
    await open();
    await until(async () => assert.deepEqual(await stored(page), { [server]: [server] }));
    await open();
    await runs();
    assert.deepEqual(await running(page), whole(server));
  });

  for (const [what, addresses] of [['the page', ['/']], ['everything', null]]) {
    await testNew(`${what} of the ${mine} version is lost, the server has the ${server} one: it starts whole, nothing of it is kept`, async (phone) => {
      const { page, open, runs } = phone;
      await opened(phone, mine);
      await lose(page, addresses);
      network.rewrite = SERVED[server];
      network.rule('GET', /^\/sw\.js/, 'cut', 99);
      for (let times = 0; times < 2; times++) {
        await open();
        await runs();
        assert.deepEqual(await running(page), whole(server));
        assert.ok(!Object.values(await stored(page)).flat().includes(server));
      }
      // The server goes back to the version of the worker.
      network.rewrite = SERVED[mine];
      for (let times = 0; times < 2; times++) {
        await open();
        await runs();
        assert.deepEqual(await running(page), whole(mine));
      }
      assert.deepEqual(await stored(page), { [mine]: [mine] });
      network.rule('GET', FILES, 'cut', 999);
      await open();
      await runs();
    });
  }
}

for (const [name, addresses] of [['one module', [MODULE]], ['everything', null]]) {
  await testNew(`${name} is lost and the next version has the same page: one Zkusit znovu, and the way back is open`, async (phone) => {
    const { page, open, runs, fails, retry } = phone;
    await opened(phone, 'usual');
    await lose(page, addresses);
    network.rewrite = otherWithTheSamePage;
    // The next version does not get installed.
    network.rule('GET', /^\/sw\.js/, 'cut', 999);
    await open();
    await fails();
    await retry();
    for (let times = 0; times < 3; times++) {
      await runs();
      assert.deepEqual(await running(page), { page: 'usual', main: 'other' });
      await open();
    }
    await runs();
    network.rewrite = null;
    for (let times = 0; times < 3; times++) {
      await open();
      await runs();
      await sleep(500);
    }
    assert.deepEqual(await running(page), whole('usual'));
    network.rule('GET', FILES, 'cut', 999);
    await open();
    await runs();
  });
}

await testNew('something before the app changes one module, and it is lost: one Zkusit znovu, then it always starts', async ({ page, open, runs, kept, fails, retry }) => {
  let version = '00001';
  network.rewrite = (address, text) => (address === '/sw.js' ? text.replace(/VERSION = '...../, `VERSION = '${version}`) : moduleMeddler(address, text));
  await open();
  await runs();
  await kept();
  await lose(page, [MODULE]);
  await open();
  await fails();
  await retry();
  for (let times = 0; times < 3; times++) {
    await runs();
    await open();
  }
  await runs();
  version = '00002';
  await open();
  await until(async () => assert.ok((await page.evaluate(() => caches.keys())).every((name) => name.startsWith(version))));
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testNew('the page is lost and the server is just starting: the other files stay', async (phone) => {
  const { page, open, runs } = phone;
  await opened(phone, 'usual');
  await lose(page, ['/']);
  network.rule('GET', /^\/$/, 'limit', 1);
  await open();
  await page.getByText('Too Many Requests').waitFor();
  assert.deepEqual(await stored(page), { usual: ['usual'] });
  await open();
  await runs();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await testNew('something before the app changes the page and a module: kept, updated and mended as ever', async ({ page, open, runs, kept, fails, retry }) => {
  let version = '00001';
  network.rewrite = (address, text) => (address === '/sw.js' ? text.replace(/VERSION = '...../, `VERSION = '${version}`) : meddler(address, text));
  const isKept = () => until(async () => {
    assert.ok((await page.evaluate(() => caches.keys())).every((name) => name.startsWith(version)));
    assert.deepEqual(Object.values(await stored(page)), [['other']]);
  });
  const startsAlone = async () => {
    const rule = network.rule('GET', FILES, 'cut', 999);
    await open();
    await runs();
    rule.times = 0;
  };
  await open();
  await runs();
  await kept();
  await isKept();
  await startsAlone();
  version = '00002';
  await open();
  await runs();
  await isKept();
  await startsAlone();
  await lose(page, ['/']);
  await open();
  await runs();
  await lose(page, null);
  await open();
  await runs();
  // A new version brings the files back to the phone.
  version = '00003';
  await open();
  await isKept();
  await lose(page, [MODULE]);
  await open();
  await fails();
  await retry();
  await runs();
  version = '00004';
  await open();
  await isKept();
  await startsAlone();
});

await testNew('something before the app changes the page and a module, and one start fails: Zkusit znovu leaves the kept files be', async ({ page, open, runs, kept, fails, retry }) => {
  const hanging = 'async function answer(path) {';
  network.rewrite = (address, text) => (address === '/sw.js'
    ? text.replace(hanging, `${hanging} if (path === '/js/when.js' && !self.once) { self.once = true; await new Promise(() => {}); }`)
    : meddler(address, text));
  await open();
  await runs();
  await kept();
  await open();
  await fails();
  await retry();
  await runs();
  network.rule('GET', FILES, 'cut', 999);
  await open();
  await runs();
});

await end();
