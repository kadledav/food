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
  wipe,
  settled,
  go,
  fresh,
  button,
  link,
  text,
  online,
  choosePhoto,
  typeCode,
  openProduct,
} = await start({ beforeEach: 'startOver' });

await test('a doubted value has to be filled in', async () => {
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
});

await test('Upravit of an own food returns to the scan', async () => {
  assert.match(await text('.product'), /vlastních potravin/);
  await link('Upravit').click();
  await page.getByLabel('Tuky (g)').fill('4');
  await button('Uložit').click();
  await until(async () => assert.match(await text('.product'), /tuky 4 g/));
  await link('Zpět').click();
});

await test('the package form keeps what is typed', async () => {
  await typeCode('8590000000046');
  await link('Doplnit podle obalu').click();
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
  await page.locator('dialog').getByRole('button', { name: 'Odejít' }).click();
  await link('Doplnit podle obalu').click();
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

await test('after the photo of a table the day says what is left to do', async () => {
  await typeCode('8590000000046');
  await link('Doplnit podle obalu').waitFor();
  const f = codePhoto(YOGURT);
  await choosePhoto(f, 'Vyfotit tabulku');
  await page.locator('.capture img').waitFor();
  await page.getByLabel('Poznámka').fill('obal, 50 g');
  await page.locator('.capture').getByRole('button', { name: 'Zapsat' }).click();
  const e = await until(async () => {
    const l = await entries();
    assert.ok(l[0]?.label, JSON.stringify(l[0]?.analysis?.state));
    return l[0];
  }, 15000);
  await until(async () => assert.match(await text('.day'), /Zkontroluj hodnoty z obalu, pak ho příště poznám/), 15000);
  await page.getByText('Zkontroluj hodnoty z obalu').click();
  await page.getByText('mezi vlastní potraviny?').waitFor();
  await button('Uložit', { exact: true }).click();
  await page.getByText('mezi vlastní potraviny?').waitFor({ state: 'detached' });
  await go('/');
  assert.ok(!/Zkontroluj/.test(await text('.day')));
  for (const f of await api('GET', '/foods')) await api('DELETE', '/foods/' + f.id);
  await wipe();
});

await test('the same words before writing and after', async () => {
  await wipe();
  await openProduct(YOGURT);
  assert.match(await text('.advice'), /^Tuk se vejde/);
  await button('Zapsat').click();
  await until(async () =>
    assert.match(await text('.entries, .meals'), /Tuk se vejde, neví se, jestli je smažené, tučné nebo ostré/),
  );
  const d = await text('.day');
  assert.ok(!/Nejisté/.test(d));
  await page.locator('.meals .meal').first().click();
  await page.locator('.entry .verdict').first().waitFor();
  assert.match(await text('.entry .verdict'), /Tuk se vejde/);
  await wipe();
});

await test('the rows on today', async () => {
  await wipe();
  network.down = true;
  await typeCode(YOGURT);
  await go('/');
  network.down = false;
  await online();
  await until(async () => assert.match(await text('.day'), /Ještě nezapsané, vyber, kolik/));
  await page.locator('.meals .meal').first().click();
  await page.locator('.advice').waitFor();
  await button('Zapsat', { exact: true }).click();
  await until(async () => assert.match(await text('.day'), /Tuk se vejde, neví se, jestli je smažené, tučné nebo ostré/));
  await wipe();
});

await end();
