// The form with the values of a package.

import assert from 'node:assert/strict';

import { codePhoto } from '../lib/barcode-pictures.mjs';
import { sleep, until } from '../lib/time.mjs';
import { start, YOGURT } from '../lib/world.mjs';

const {
  page,
  network,
  test,
  end,
  api,
  entries,
  settled,
  go,
  fresh,
  button,
  link,
  dialogButton,
  text,
  online,
  choosePhoto,
  typeCode,
  openProduct,
  formButton,
} = await start({ beforeEach: 'startOver' });

await test('a doubted value has to be filled in; Upravit of an own food returns to the scan', async () => {
  await typeCode('8590000000121');
  await page.locator('.advice').waitFor();
  await link('Opravit podle obalu').first().click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  assert.equal(await page.getByLabel('Energie (kcal)').inputValue(), '66');
  assert.match(await text('.plain-page'), /Nejisté: 0 g, možná až 3,2 g/);
  await button('Uložit').click();
  await until(async () => assert.match(await text('.plain-page'), /tuky zadej jako číslo/));
  assert.equal((await api('GET', '/foods')).length, 0);
  await page.getByLabel('Tuky (g)').fill('3');
  await button('Uložit').click();
  await page.locator('.advice').waitFor();
  const f = await api('GET', '/foods');
  assert.equal(f[0].per_100.fat, 3);

  assert.match(await text('.product'), /vlastních potravin/);
  await link('Upravit').click();
  await page.getByLabel('Tuky (g)').fill('4');
  await button('Uložit').click();
  await until(async () => assert.match(await text('.product'), /tuky 4 g/));
  await link('Zpět').click();
});

await test('the package form keeps what is typed', async () => {
  await typeCode('8590000000046');
  await link('Opsat z obalu').click();
  await page.getByLabel('Tuky (g)').fill('4');
  await page.getByLabel('Název').fill('Moje šunka');
  await sleep(700);
  await page.reload();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '4');
  assert.equal(await page.getByLabel('Název').inputValue(), 'Moje šunka');
  await fresh();
  assert.match(await text('.meals'), /Rozepsané hodnoty z obalu/);
  await page.locator('.meals .meal').first().click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '4');
  await link('Zpět').click();
  await dialogButton('Odejít').click();
  await link('Opsat z obalu').click();
  await page.getByLabel('Název').waitFor();
  assert.equal(await page.getByLabel('Tuky (g)').inputValue(), '');
  await page.getByLabel('Tuky (g)').fill('5');
  await sleep(600);
  await button('Uložit').click();
  await page.locator('.advice').waitFor();
  await link('Zpět').click();
  await settled();
  assert.ok(!/Rozepsané/.test(await text('.meals')));
});

await test('the same words before writing and after', async () => {
  await openProduct(YOGURT);
  assert.match(await text('.advice'), /^Tuk se vejde/);
  await button('Zapsat').click();
  await until(async () =>
    assert.match(await text('.entries, .meals'), /Tuk se vejde, zkontroluj, jestli to není smažené nebo ostré/),
  );
  const d = await text('.day');
  assert.ok(!/Nejisté/.test(d));
  await page.locator('.meals .meal').first().click();
  await page.locator('.entry .verdict').first().waitFor();
  assert.match(await text('.entry .verdict'), /Tuk se vejde/);
});

await test('the rows on today', async () => {
  network.down = true;
  await typeCode(YOGURT);
  await go('/');
  network.down = false;
  await online();
  await until(async () => assert.match(await text('.day'), /Ještě nezapsané, vyber, kolik/));
  await page.locator('.meals .meal').first().click();
  await page.locator('.advice').waitFor();
  await button('Zapsat', { exact: true }).click();
  await until(async () => assert.match(await text('.day'), /Tuk se vejde, zkontroluj, jestli to není smažené nebo ostré/));
});

await end();
