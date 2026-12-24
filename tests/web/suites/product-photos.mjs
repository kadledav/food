// A photo with a barcode: the product is offered, the photo is not lost.

import assert from 'node:assert/strict';

import { codePhoto, twoCodesPhoto, moduleOf } from '../lib/barcode-pictures.mjs';
import { takenAt } from '../lib/photos.mjs';
import { day, sleep, until } from '../lib/time.mjs';
import { start, YOGURT, BISCUITS } from '../lib/world.mjs';

const {
  page,
  network,
  test,
  end,
  entries,
  wipe,
  asJpeg,
  settled,
  go,
  fresh,
  startOver,
  button,
  link,
  dialogButton,
  text,
  noDialog,
  choosePhoto,
} = await start({ beforeEach: 'startOver' });

const count = async () => (await entries()).length;
const formButton = (name) => page.locator('.capture').getByRole('button', { name });
/** Throws the filled form of a meal away. */
const throwAway = async () => {
  await formButton('Zahodit').click();
  await dialogButton('Zahodit').click();
  await noDialog();
};
const share = (part, options = {}) => codePhoto(BISCUITS, { module: moduleOf(part), angle: 3, ...options });

await test('a photo with a code: the product instead of the form, the photo is kept', async () => {
  await go('/');
  await choosePhoto('Vyfotit', codePhoto('8590000000022'));
  await page.locator('.advice').waitFor();
  assert.ok(!network.seen.some((s) => /analyse/.test(s)));
  const a = await button('Rozebrat fotku').boundingBox(),
    z = await button('Zapsat').boundingBox();
  assert.ok(a.height >= z.height * 0.95);
  await link('Zpět').click();
  await page.getByText('Načtené kódy').waitFor();
  assert.match(await text('.meals'), /Máslové sušenky/);
  assert.equal(await page.locator('.meals img.thumbnail').count(), 1);
});

await test('back to the photo: the usual form, sent as a meal once', async () => {
  await page.locator('.meals .meal').first().click();
  await button('Rozebrat fotku').click();
  await page.locator('.capture img').waitFor();
  await page.getByText('Na fotce je čárový kód').waitFor();
  const n = await count();
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  await until(async () => assert.equal(await count(), n + 1));
  assert.ok(!/Načtené kódy/.test(await text('.meals')));
});

await test('who has begun to write is not disturbed', async () => {
  await go('/');
  network.startOver();
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Můžu tohle?').click()]);
  await page.evaluate(() => {
    const o = new MutationObserver(() => {
      const n = document.querySelector('#note');
      if (!n) return;
      o.disconnect();
      n.dispatchEvent(new KeyboardEvent('keydown', { key: 's', bubbles: true }));
    });
    o.observe(document.body, { childList: true, subtree: true });
  });
  await ch.setFiles(codePhoto('8590000000022', { sigma: 2.4 }));
  await page.locator('#note').pressSequentially('s čajem');
  await page.getByText('Na fotce je čárový kód').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 's čajem');
  await button('Ukázat výrobek').click();
  await page.locator('.advice').waitFor();
  await button('Rozebrat fotku').click();
  await page.locator('.capture img').waitFor();
  assert.equal(await page.locator('#note').inputValue(), 's čajem');
  assert.match(await text('dialog h2'), /Můžu tohle/);
  await page.locator('.capture').getByRole('button', { name: 'Zahodit' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Zahodit' }).click();
  await settled();
  assert.equal(await page.locator('dialog').count(), 0);
});

await test('a photo without a code stays a photo', async () => {
  await go('/');
  await choosePhoto('Vyfotit', codePhoto(null));
  await page.locator('.capture img').waitFor();
  await sleep(1500);
  assert.equal(await page.locator('.capture').count(), 1);
  assert.ok(!/čárový/.test(await text('dialog')));
  await page.locator('.capture').getByRole('button', { name: 'Zahodit' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Zahodit' }).click();
});

await test('two codes in a photo of a meal: a line, then a choice', async () => {
  await go('/');
  await choosePhoto(twoCodesPhoto({ code: YOGURT, share: 0.36 }, { code: BISCUITS, share: 0.3 }));
  await page.getByText('Na fotce je víc čárových kódů').waitFor();
  await settled();
  assert.equal(await page.locator('.capture').count(), 1);
  await button('Vybrat výrobek').click();
  await button('8 590000 000022').waitFor();
  await settled();
  await button('8 590000 000022').click();
  await until(async () => assert.match(await text('.product h1'), /Máslové/));
  await startOver();
});

await test('Zapsat just as the code is found: once, and the form stays closed', async () => {
  const said = [];
  for (const at of [0, 20, 40, 60, 80, 100, 130, 160, 200]) {
    await wipe();
    await startOver();
    await page.evaluate((at) => {
      const o = new MutationObserver(() => {
        if (!document.querySelector('.capture img')) return;
        o.disconnect();
        setTimeout(() => {
          const f = document.querySelector('.capture');
          f?.requestSubmit();
        }, at);
      });
      o.observe(document.body, { childList: true, subtree: true });
    }, at);
    await choosePhoto(codePhoto(BISCUITS));
    await sleep(1300);
    const n = (await entries()).length,
      where = await page.evaluate(() =>
        [document.querySelector('.capture') ? 'form' : '', document.querySelector('.product') ? 'product' : ''].join(''),
      );
    said.push(`${at}:${n}${where}`);
    assert.ok((n === 1 && where === '') || (n === 0 && where === 'product'), `${at}: ${n} ${where}`);
    await page.goto('about:blank');
    await page.goto(network.url);
    await page.locator('.left').waitFor();
    await settled();
    assert.equal(await page.locator('.capture').count(), 0, `${at}: opened again`);
  }
  await wipe();
  await startOver();
});

await test('a photo from the gallery with a code keeps the offer of its time', async () => {
  await go('/');
  const f = takenAt(await asJpeg(codePhoto(BISCUITS)), day(-1).replaceAll('-', ':') + ' 08:05:00');
  await button('Jinak').click();
  const [ch] = await Promise.all([page.waitForEvent('filechooser'), button('Galerie').first().click()]);
  await ch.setFiles(f);
  await page.locator('.advice').waitFor();
  assert.match(await text('.answer-top'), /Vyfoceno včera 8:05/);
  await button('Rozebrat fotku').click();
  await page.locator('.capture img').waitFor();
  assert.match(await text('.capture'), /Vyfoceno včera 8:05/);
  await button('Ukázat výrobek').click();
  await page.locator('.advice').waitFor();
  await button('Použít ten čas').click();
  await until(async () => assert.match(await text('.answer-top'), /včera 8:05/));
  await until(async () => assert.ok(!/Vyfoceno/.test(await text('.answer-top'))));
  await until(async () => assert.match(await text('.product'), /ten den/));
  await button('Zapsat výrobek').click();
  const e = await until(async () => {
    const l = await entries(-1);
    assert.equal(l.length, 1);
    return l[0];
  });
  assert.equal(e.time, '08:05');
  await wipe();
});

await test('a product from a photo thrown away comes back with the photo', async () => {
  await go('/');
  await choosePhoto(codePhoto(BISCUITS));
  await page.locator('.advice').waitFor();
  await settled();
  await button('Zahodit').click();
  await page.locator('.just-written .written').waitFor();
  const x = await text('.just-written');
  assert.match(x, /Zahozeno Máslové/);
  assert.ok(!/Načtené/.test(await text('.day')));
  await button('Vrátit').click();
  await until(async () => assert.match(await text('.day'), /Načtené kódy/));
  assert.equal(await page.locator('.just-written .written').count(), 0);
  assert.equal(await page.locator('.meals img.thumbnail').count(), 1);
  await page.locator('.meals .meal').first().click();
  await button('Rozebrat fotku').click();
  await page.locator('.capture img').waitFor();
  await page.locator('.capture').getByRole('button', { name: 'Zahodit' }).click();
  await page.locator('dialog').last().getByRole('button', { name: 'Zahodit' }).click();
  await settled();
  await fresh();
  await choosePhoto(codePhoto(BISCUITS));
  await page.locator('.advice').waitFor();
  await button('Zahodit').click();
  await page.locator('.just-written .written').waitFor();
  await fresh();
  assert.ok(!/Načtené|Zahozeno/.test(await text('.day')));
});

await end();
