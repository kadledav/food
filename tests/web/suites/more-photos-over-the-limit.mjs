// More photos than there are analyses left today: said before they are sent.

import assert from 'node:assert/strict';

import { takenAt } from '../lib/photos.mjs';
import { day, until } from '../lib/time.mjs';
import { start } from '../lib/world.mjs';

const { page, test, end, entries, photo, fresh, button, reads, choosePhoto, link, dialogButton, ask, text } = await start({ dailyAnalyses: 2 });

const shots = () => Promise.all(['07:50', '12:10', '18:40'].map(async (time, index) => takenAt(await photo({ hue: 60 * index }), `${day(-1)} ${time}:00`)));
const choose = async () => {
  await button('Jinak').click();
  await choosePhoto(await shots(), page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }));
};

await test('two are left for three photos: which one gets no values is said before', async () => {
  await choose();
  await reads(/Dnes už zbývají jen 2 rozbory a k zapsání jsou 3 jídla\. Poslední jídlo se zapíše bez hodnot\. Zítra u něj/, '.photos');
  await button('Vynechat').first().click();
  await reads(/Rozbor vezme 2 z 2, které dnes zbývají/, '.photos');
  await button('Vrátit').click();
  await reads(/Poslední jídlo se zapíše bez hodnot/, '.photos');
  await button('Zapsat vše').click();
  await until(async () => {
    const found = (await entries(-1)).map(({ time, analysis: { state, failure } }) => [time, state, failure?.code ?? null]);
    assert.deepEqual(found, [['07:50', 'done', null], ['12:10', 'done', null], ['18:40', 'failed', 'daily_limit']]);
  });
});

await test('photos without a time are counted one by one before anybody says when they were', async () => {
  await fresh();
  await button('Jinak').click();
  const files = await Promise.all([10, 130, 250].map((hue) => photo({ hue })));
  await choosePhoto(files, page.getByRole('group', { name: 'Nové jídlo' }).getByRole('button', { name: 'Galerie' }));
  await reads(/k zapsání jsou 3 jídla|\(2 na den\)\. Všechna se zapíšou bez hodnot/, '.photos');
  // Said also for those that are still being made ready.
  await reads(/3 fotky neříkají, kdy vznikly/, '.photos');
  await button('Jedno jídlo').click();
  await reads(/\(2 na den\)\. Jídlo se zapíše bez hodnot/, '.photos');
  await link('Zahodit').click();
  await dialogButton('Zahodit').click();
  // The next address is not to meet this one on its way.
  await page.locator('.left').waitFor();
});

await test('its values can be found out later, as it was said', async () => {
  const [, , last] = await entries(-1);
  await page.goto(page.url().replace(/#.*/, `#/entries/${day(-1)}/${last.id}`));
  await button('Zkusit znovu').waitFor();
});

await test('none is left: said before', async () => {
  await fresh();
  await choose();
  await reads(/Dnešní rozbory jsou vyčerpané \(2 na den\)\. Všechna se zapíšou bez hodnot/, '.photos');
});

await test('a question over the limit says that nothing was written, and never that a meal was', async () => {
  await link('Zahodit').click();
  await dialogButton('Zahodit').click();
  await page.locator('.left').waitFor();
  await ask('svíčková', { isAwaited: false });
  await reads(/Bez odpovědi\. .*Nic se nezapsalo, zeptej se znovu/);
  assert.doesNotMatch(await text(), /Jídlo zůstane/);
});

await end();
