// The waist: a quiet number under the weight, on a network that loses and with
// another phone.

import assert from 'node:assert/strict';

import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, network, test, end, api, go, button, dialogButton, text, reads, changeProfile } = await start();

const PUT = /\/waists\//;
const stored = async (offset = 0) => (await api('GET', `/waists?from=${day(offset)}&to=${day(offset)}`)).points.map(({ cm }) => cm).join();
const measure = async (cm) => {
  await button('Zapsat pas').click();
  await page.locator('#waist').fill(cm);
  await dialogButton('Uložit').click();
};
const noSheet = () => page.getByRole('dialog').waitFor({ state: 'detached' });
const allSent = () => until(async () => assert.equal(await page.locator('.unsent-weight').count(), 0), 40_000);

await test('without one there is only a quiet button and no word about it', async () => {
  await go('/prehled');
  await button('Zapsat pas').waitFor();
  assert.equal(await page.locator('.waist').count(), 0);
  assert.equal((await text('.overview')).match(/pas\b/gi).length, 1);
});

await test('the first one: written with a comma, wrong ones refused in words', async () => {
  await go('/prehled');
  await measure('8,2');
  await page.getByText('Pas musí být 40 až 250 cm.').waitFor();
  await page.locator('#waist').fill('osm');
  await dialogButton('Uložit').click();
  await page.getByText('Pas zadej v centimetrech, třeba 82,5.').waitFor();
  await page.locator('#waist').fill('82,5');
  await dialogButton('Uložit').click();
  await noSheet();
  await page.locator('.waist').waitFor();
  assert.equal(await stored(), '82.5');
  assert.match(await text('.waist .weight-now'), /82,5 cm dnes/);
  // Nothing is known about the person.
  assert.doesNotMatch(await text('.waist'), /výšky/);
  assert.equal(await page.locator('.waist .chart').count(), 0);
});

await test('more of them: a chart, a correction, next to the height the same sentence for each', async () => {
  // A slip of the finger is asked about, not refused: "189" for a waist.
  await go('/prehled');
  await measure('189');
  await reads(/Opravdu 189 cm\?.*189 cm je o \d+(,\d)? cm víc než naposledy/, 'dialog >> nth=-1');
  if (process.env.FOOD_SHOTS) await page.screenshot({ path: `${process.env.FOOD_SHOTS}/pas-opravdu.png` });
  await dialogButton('Opravit').click();
  await page.locator('#waist').fill('82,5');
  await dialogButton('Uložit').click();
  await noSheet();
  assert.equal(await stored(), '82.5');
  await api('PUT', `/waists/${day(-62)}`, { cm: 86 });
  await api('PUT', `/waists/${day(-31)}`, { cm: 84.2 });
  await api('PUT', `/weights/${day()}`, { kg: 70 });
  await changeProfile({ height_cm: 170, birth_year: 1985 });
  await go('/prehled');
  await page.locator('.waist .chart svg').waitFor();
  const sentence = (share) => new RegExp(`To je ${share} výšky\\. Britské zdravotnické doporučení \\(NICE\\) je držet pas pod polovinou výšky, u tebe tedy pod 85 cm\\.`);
  assert.match(await text('.waist'), sentence('0,49'));
  await button('Opravit pas').click();
  await page.locator('#waist').fill('94');
  await dialogButton('Uložit').click();
  await noSheet();
  await until(async () => assert.match(await text('.waist'), sentence('0,55')));
  assert.equal(await page.locator('.waist .error, .waist .chart-over').count(), 0);
  await page.getByText('Všechna měření pasu').click();
  assert.equal(await page.locator('.waist .again-list > li').count(), 3);
  await page.locator('.waist .again').first().click();
  await dialogButton('Smazat').click();
  await noSheet();
  await until(async () => assert.equal(await stored(), ''));
});

await test('without a signal it waits in the phone, also over a reload, and goes by itself', async () => {
  await go('/prehled');
  network.down = true;
  await measure('83,1');
  await noSheet();
  await page.getByText('Pas čeká v telefonu').waitFor();
  assert.match(await text('.waist'), /Dnes 83,1 cm/);
  network.down = false;
  await page.reload();
  await until(async () => assert.equal(await stored(), '83.1'), 40_000);
  await allSent();
});

await test('the older one is late: the last entered one stays', async () => {
  await go('/prehled');
  const lost = network.rule('PUT', PUT, 'lose', 1);
  await measure('83,4');
  await noSheet();
  await measure('83,6');
  await noSheet();
  await allSent();
  assert.equal(await stored(), '83.6');
  assert.equal(lost.hits, 1);
});

await test('another phone wrote meanwhile: asked, not overwritten; both answers', async () => {
  for (const yes of [false, true]) {
    await api('DELETE', `/waists/${day()}`);
    await go('/prehled');
    network.down = true;
    await measure('82');
    await noSheet();
    await api('PUT', `/waists/${day()}`, { cm: 81 });
    network.down = false;
    await page.getByText('Pro ten den je mezitím uložený jiný pas, 81 cm.').waitFor({ timeout: 40_000 });
    assert.equal(await stored(), '81');
    await button(yes ? 'Ano, přepsat' : 'Zahodit').click();
    await allSent();
    await until(async () => assert.equal(await stored(), yes ? '82' : '81'));
  }
});

await test('in the report only when there is one', async () => {
  await go('/pro-lekare');
  await page.locator('.paper').waitFor();
  assert.match(await text('.paper'), /Pas po dnech \| .*82 cm/);
  for (const offset of [0, -31, -62]) await api('DELETE', `/waists/${day(offset)}`);
  await go('/pro-lekare');
  await page.locator('.paper').waitFor();
  assert.doesNotMatch(await text('.paper'), /Pas\b/);
});

await end();
