// More or less of one food in a meal: the slider on the screen of the meal.

import assert from 'node:assert/strict';

import { day, sleep, until, untilTrue } from '../lib/time.mjs';
import { engine, item, newKey, start, YOGURT } from '../lib/world.mjs';

const w = await start({ analysisDelay: 1, beforeEach: 'startOver' });
const { context, page, network, test, end, api, addEntry, addPhotoEntry, analysed, settled, go, fresh, openEntry, button, dialogButton, noDialog, text, reads, online } = w;

const entry = (id) => api('GET', `/entries/${id}`);
const gramsOf = async (id) => (await entry(id)).items.map(({ grams }) => grams);
const weighs = (id, grams, ms) => until(async () => assert.deepEqual(await gramsOf(id), grams), ms);
/** Nothing of it waits in the phone. */
const isSent = () => until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('amount').length), 0), 40_000);
const food = (name) => button(new RegExp(`^${name} `));
const wayBack = (name) => button(`Vrátit množství: ${name}`);
const slider = () => page.getByRole('slider', { name: 'Množství' });
const exact = () => page.getByLabel('Gramy', { exact: true });
const spoken = async () => (await slider().getAttribute('aria-valuetext')).replaceAll('\u00a0', ' ');
const contents = async () => (await page.getByRole('heading', { name: 'Z čeho se to skládá' }).locator('xpath=ancestor::section[1]').innerText()).replaceAll('\u00a0', ' ');
const open = async (name) => {
  await food(name).click();
  await slider().waitFor();
};
const slide = (value) => slider().evaluate((input, wanted) => {
  input.value = wanted;
  input.dispatchEvent(new Event('input', { bubbles: true }));
}, value);
const save = async () => {
  await dialogButton('Uložit').click();
  await noDialog();
};
const change = async (name, value) => {
  await open(name);
  await slide(value);
  await save();
};
const back = async () => {
  network.down = false;
  await online();
};

const SCHNITZEL = { ...item('smažený řízek', 200, 480, 38, 24, 22, 27, 2), saturated_fat: 4.4, sugars: null, salt: 2.4 };
const SALAD = item('bramborový salát', 187, 260, 5, 30, 12, 15, 3);
const lunch = () => addEntry(0, '00:02', 'lunch', 'Řízek se salátem', [SCHNITZEL, SALAD], ['fried']);
/** A quarter more of the same food. */
const heavier = (one) => Object.fromEntries(Object.entries(one).map(([name, value]) => [name, typeof value === 'number' ? value * 1.25 : value]));
/** As the model has found it. */
const found = async () => {
  const { id } = await addPhotoEntry({ hue: 90, time: '00:02', meal: 'lunch' });
  return analysed(id);
};
/** Another half of the first food, from the sheet that is open. */
const halve = async ({ grams }) => {
  await exact().fill(String(grams / 2).replace('.', ','));
  await save();
  return grams / 2;
};

await test('less and more at once on the screen, all values in proportion, the unknown ones stay unknown', async () => {
  const { id } = await lunch();
  await openEntry(id);
  assert.match(await contents(), /Nesedí váha\? Klepni na ni\./);
  await open('smažený řízek');
  assert.equal(await spoken(), '200 g');
  assert.deepEqual(await slider().evaluate(({ min, max, step }) => [min, max, step]), ['50', '500', '10']);
  await slide(150);
  assert.equal(await spoken(), '150 g');
  assert.equal(await exact().inputValue(), '150');
  assert.match(await text('.amount-item'), /^360 kcal, až 20 g tuku$/);
  assert.match(await text('.amount-meal'), /Celé jídlo \| Energie \| 620 kcal \| Bílkoviny \| 34 g \| Cukry \| neví se \| Tuky \| až 35 g.*Tímhle až 35 g tuku, pak dnes zbývá 15 g.*limit na jídlo je 15 g/);
  assert.deepEqual(await gramsOf(id), [200, 187], 'nothing is saved while it moves');
  await save();
  await weighs(id, [150, 187]);
  const less = (await entry(id)).items;
  assert.deepEqual(less[0], { ...less[0], kcal: 360, protein: 28.5, carbs: 18, fat: 16.5, fat_high: 20.3, fiber: 1.5, saturated_fat: 3.3, salt: 1.8 });
  assert.equal(less[0].sugars, null);
  assert.deepEqual([less[1].kcal, less[1].fat, less[1].salt], [260, 12, null]);
  await isSent();
  await settled();
  assert.match(await contents(), /150 g, 360 kcal[^]*Původně 200 g/);
  await change('smažený řízek', 300);
  await weighs(id, [300, 187]);
  const [more] = (await entry(id)).items;
  // From the first values, not from the rounded ones of the less.
  assert.deepEqual([more.kcal, more.fat, more.fat_high, more.sugars], [720, 33, 40.5, null]);
});

await test('one tap brings the first weight and its very values back', async () => {
  const { id } = await lunch();
  const { items } = await entry(id);
  await openEntry(id);
  assert.equal(await wayBack('smažený řízek').count(), 0);
  await change('smažený řízek', 70);
  await isSent();
  await change('smažený řízek', 440);
  await isSent();
  await change('bramborový salát', 100);
  await weighs(id, [440, 100]);
  await isSent();
  // Also after the app was closed.
  await fresh();
  await openEntry(id);
  await wayBack('smažený řízek').click();
  await weighs(id, [200, 100]);
  await wayBack('bramborový salát').click();
  await weighs(id, [200, 187]);
  await isSent();
  assert.deepEqual((await entry(id)).items, items);
  await until(async () => assert.doesNotMatch(await contents(), /Původně/));
});

await test('an exact number, the buttons and the keyboard', async () => {
  const { id } = await lunch();
  await openEntry(id);
  await open('bramborový salát');
  // The estimate lies between two steps, and is shown as it is.
  assert.equal(await spoken(), '187 g');
  assert.equal(await slider().inputValue(), '190');
  await button('Přidat 5 g').click();
  assert.equal(await exact().inputValue(), '190');
  await button('Ubrat 5 g').click();
  await button('Ubrat 5 g').click();
  assert.equal(await exact().inputValue(), '180');
  // Quick taps are all meant.
  await button('Ubrat 5 g').dblclick();
  assert.equal(await exact().inputValue(), '170');
  await slider().focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  assert.equal(await spoken(), '187 g', 'the place of the estimate is the estimate');
  await page.keyboard.press('ArrowRight');
  assert.equal(await spoken(), '200 g');
  for (const wrong of ['0', '6000', 'x', '']) {
    await exact().fill(wrong);
    await dialogButton('Uložit').click();
    await page.getByText(/Napiš číslo větší než nula, nejvýš 5\s?000\sg\./).waitFor();
  }
  await page.keyboard.type('163,5');
  await page.keyboard.press('Enter');
  await noDialog();
  await weighs(id, [200, 163.5]);
  await isSent();
  // More than the slider has.
  await open('bramborový salát');
  await exact().fill('900');
  assert.equal(await spoken(), '900 g');
  await save();
  await weighs(id, [200, 900]);
});

await test('what was only looked at changes nothing, and a change is not thrown away by a slip', async () => {
  const { id, revision } = await lunch();
  await openEntry(id);
  await open('smažený řízek');
  await save();
  await open('smažený řízek');
  await slide(150);
  await page.mouse.click(200, 5);
  assert.equal(await slider().count(), 1);
  await page.keyboard.press('Escape');
  await dialogButton('Nechat').click();
  assert.equal(await spoken(), '150 g');
  await dialogButton('Zrušit').click();
  await dialogButton('Zahodit').click();
  await noDialog();
  await sleep(500);
  assert.equal((await entry(id)).revision, revision);
});

await test('the steps fit the size', async () => {
  const { id } = await addEntry(0, '00:02', 'lunch', 'Drobnosti', [item('petržel', 0.8, 1, 0, 0, 0, 0, 0), item('ořechy', 12, 76, 2, 2, 7), item('chléb', 60, 150, 5, 30, 1), item('polévka', 1800, 700, 30, 90, 20)]);
  await openEntry(id);
  const scale = async (name) => {
    await open(name);
    const range = await slider().evaluate(({ min, max, step }) => [min, max, step].map(Number));
    await dialogButton('Zrušit').click();
    await noDialog();
    return range;
  };
  assert.deepEqual(await scale('petržel'), [0.2, 2, 0.1]);
  assert.deepEqual(await scale('ořechy'), [3, 30, 1]);
  assert.deepEqual(await scale('chléb'), [15, 150, 5]);
  assert.deepEqual(await scale('polévka'), [450, 4500, 50]);
});

await test('without a signal it counts at once, more changes wait together and get there after a reload', async () => {
  const { id } = await lunch();
  await fresh();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 150);
  await change('bramborový salát', 100);
  await change('smažený řízek', 100);
  await button(/^Tuk navíc/).first().click();
  await button('Lžička 5 g').click();
  await reads(/Tímhle až 27 g tuku/, '.impact');
  assert.match(await contents(), /100 g, 240 kcal[^]*Původně 200 g[^]*100 g, 139 kcal[^]*Původně 187 g[^]*tuk navíc/);
  assert.equal(await page.locator('.verdict:is(.ok, .careful, .avoid)').count(), 0, 'the verdict was about another weight');
  await go('/');
  await reads(/Změna množství čeká na odeslání/, '.meals');
  const left = await text('.left-amount');
  await page.reload();
  await page.locator('.left').waitFor();
  await settled();
  assert.equal(await text('.left-amount'), left);
  assert.deepEqual(await gramsOf(id), [200, 187]);
  await back();
  await weighs(id, [100, 100, 5], 40_000);
  await isSent();
  await settled();
  assert.equal(await text('.left-amount'), left);
});

await test('taken back before it could leave, nothing is sent', async () => {
  const { id, revision } = await lunch();
  await openEntry(id);
  network.down = true;
  // The phone knows that it has no signal, so nothing even tries to leave.
  await context.setOffline(true);
  await change('smažený řízek', 150);
  await wayBack('smažený řízek').click();
  await until(async () => assert.doesNotMatch(await contents(), /Původně/));
  await context.setOffline(false);
  network.seen.length = 0;
  await back();
  await sleep(1500);
  assert.equal((await entry(id)).revision, revision);
  assert(!network.seen.some((one) => /^PUT/.test(one)));
});

await test('a lost answer changes it once, and another change meanwhile is the one that holds', async () => {
  const { id, revision } = await lunch();
  await openEntry(id);
  const lost = network.rule('PUT', new RegExp(`/entries/${id}$`), 'lose', 1);
  await change('smažený řízek', 150);
  await until(async () => assert.equal(lost.hits, 1));
  await isSent();
  assert.deepEqual(await gramsOf(id), [150, 187]);
  assert.equal((await entry(id)).revision, revision + 1, 'written once');

  const late = network.rule('PUT', new RegExp(`/entries/${id}$`), 'late', 1, 700);
  await change('smažený řízek', 120);
  await until(async () => assert.equal(late.hits, 1));
  await change('smažený řízek', 90);
  await isSent();
  await weighs(id, [90, 187]);
  assert.equal(await page.getByText('Jídlo se mezitím změnilo').count(), 0);
});

await test('a part of the portion: the weight is of what was eaten, and the whole keeps up', async () => {
  const { id } = await lunch();
  await openEntry(id);
  await button('půlka porce').click();
  await weighs(id, [100, 93.5]);
  await settled();
  await change('smažený řízek', 150);
  await weighs(id, [150, 93.5]);
  await isSent();
  await settled();
  assert.match(await contents(), /Původně 100 g/);
  assert.equal((await entry(id)).portion, 0.5);
  await button('celá porce').click();
  await weighs(id, [300, 187]);
  await settled();
  assert.match(await contents(), /Původně 200 g/);
  await wayBack('smažený řízek').click();
  await weighs(id, [200, 187]);
});

await test('a note after it corrects the meal and leaves the weight, as after any change by hand', async () => {
  const { id, items: [first, ...rest], on_note: leads } = await found();
  assert.equal(leads, 'estimate');
  await openEntry(id);
  await button('Přidat poznámku').waitFor();
  await open(first.name);
  const grams = await halve(first);
  await isSent();
  assert.equal((await entry(id)).on_note, 'either');
  await settled();
  assert.equal(await button('Přidat poznámku').count(), 0);
  await button('Opravit', { exact: true }).click();
  await page.getByLabel('Napiš, co je jinak').fill('bylo to na másle');
  await dialogButton('Opravit větou').click();
  await untilTrue(async () => (await entry(id)).analysis.correction === 'bylo to na másle');
  const { items, analysis } = await analysed(id);
  assert.equal(analysis.state, 'done');
  assert.deepEqual(items.map((one) => one.grams), [grams, ...rest.map((one) => one.grams), 10]);
});

await test('a weight and then a note without a signal get there in that order', async () => {
  const { id, items: [first, ...rest] } = await found();
  await fresh();
  await openEntry(id);
  network.down = true;
  await open(first.name);
  const grams = await halve(first);
  await page.evaluate(async (number) => { await (await import('/js/queue.js')).send({ kind: 'note', entry: { id: number }, note: 'bylo to na másle', mode: 'estimate' }); }, id);
  await back();
  await untilTrue(async () => (await entry(id)).analysis.correction === 'bylo to na másle', 40_000);
  const { items } = await analysed(id);
  assert.deepEqual(items.map((one) => one.grams), [grams, ...rest.map((one) => one.grams), 10]);
});

await test('an estimate that comes meanwhile is waited for, and other food is never given the weight', async () => {
  const { id, items: [first] } = await found();
  await openEntry(id);
  // The sheet is open while another phone says what the food really was.
  await open(first.name);
  await api('POST', `/entries/${id}/note`, { key: newKey(), mode: 'estimate', note: 'kuřecí s rýží' });
  await halve(first);
  const { items } = await analysed(id);
  assert.notEqual(items[0].name, first.name);
  await page.getByText(/Jídlo se mezitím změnilo\. Podívej se na něj a\s+uprav množství znovu\./).waitFor({ timeout: 40_000 });
  assert.deepEqual((await entry(id)).items, items);
  await go('/');
  await reads(/Množství se nezměnilo, otevři jídlo/, '.meals');
  await openEntry(id);
  await button('Zahodit', { exact: true }).click();
  await until(async () => assert.equal(await page.getByText('Jídlo se mezitím změnilo').count(), 0));
});

await test('somebody else has weighed it since: it is said, and nobody writes over the other', async () => {
  const { id, ...before } = await lunch();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 150);
  const [schnitzel, salad] = before.items;
  await api('PUT', `/entries/${id}`, { ...before, items: [heavier(schnitzel), salad] });
  await back();
  await page.getByText('Jídlo se mezitím změnilo').waitFor({ timeout: 40_000 });
  assert.deepEqual(await gramsOf(id), [250, 187]);
  // Said again about what is there now, it holds, and the refused one is gone.
  await until(async () => assert.match(await contents(), /250 g/), 40_000);
  await change('smažený řízek', 150);
  await weighs(id, [150, 187]);
  await isSent();
  assert.equal(await page.getByText('Jídlo se mezitím změnilo').count(), 0);
});

await test('another change elsewhere in the meal does not stop it, and a deleted meal takes it along', async () => {
  const { id, ...before } = await lunch();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 150);
  await api('PUT', `/entries/${id}`, { ...before, title: 'Nedělní oběd' });
  await back();
  await weighs(id, [150, 187], 40_000);
  assert.equal((await entry(id)).title, 'Nedělní oběd');
  await isSent();
  await settled();
  network.down = true;
  await change('smažený řízek', 100);
  await api('DELETE', `/entries/${id}`);
  await back();
  await isSent();
});

const PUT = (id) => new RegExp(`/entries/${id}$`);
const type = (grams) => exact().fill(String(grams));
const CHANGED = /Jídlo se mezitím změnilo\. Podívej se na něj a\s+uprav množství znovu\./;

await test('a sheet opened before the last change got through: what is confirmed last holds', async () => {
  for (const [wanted, isTypedFirst] of [[200, false], [300, false], [200, true], [300, true]]) {
    const { id } = await lunch();
    await openEntry(id);
    network.rule('PUT', PUT(id), 'slow', 1, 800);
    await change('smažený řízek', 100);
    await open('smažený řízek');
    assert.equal(await spoken(), '100 g');
    if (isTypedFirst) await type(wanted);
    await isSent();
    await settled();
    assert.equal(await spoken(), isTypedFirst ? `${wanted} g` : '100 g');
    if (!isTypedFirst) await type(wanted);
    await save();
    await weighs(id, [wanted, 187]);
    await isSent();
    assert.equal(await page.getByText('Jídlo se mezitím změnilo').count(), 0);
  }
  // The same when the signal comes back under the sheet.
  const { id } = await lunch();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 100);
  await open('smažený řízek');
  await back();
  await isSent();
  await type(200);
  await save();
  await weighs(id, [200, 187]);
  await isSent();
});

await test('what the person was shown is a weight to start from, though the phone knows an older one', async () => {
  for (const wanted of [200, 300]) {
    const before = await lunch();
    const { id, items: [schnitzel, salad] } = before;
    await openEntry(id);
    const half = Object.fromEntries(Object.entries(schnitzel).map(([name, value]) => [name, typeof value === 'number' ? value / 2 : value]));
    await api('PUT', `/entries/${id}`, { ...before, items: [half, salad] });
    await page.evaluate(async ([old, grams]) => { await (await import('/js/weighed.js')).setGrams(old, 0, grams, [{ grams: 100, portion: 1 }]); }, [before, wanted]);
    await weighs(id, [wanted, 187]);
    await isSent();
  }
});

/** A lunch whose change of the first food to 100 g waits behind a slow one of another meal, and which weighs 180 g since. */
async function behindSlow(weighElsewhere) {
  const other = await addEntry(0, '00:01', 'breakfast', 'Chleba', [item('chleba', 100, 250, 8, 50, 1, 1)]);
  const before = await lunch();
  const { id } = before;
  network.rule('PUT', PUT(other.id), 'slow', 1, 5000);
  await openEntry(other.id);
  await change('chleba', 60);
  await go(`/entries/${day()}/${id}`);
  await change('smažený řízek', 100);
  await weighElsewhere(before);
  await until(async () => assert.match(await contents(), /180 g, 432 kcal/));
  assert.equal(await page.evaluate(async (number) => (await import('/js/queue.js')).unsent('amount').find(({ entry: { id: one } }) => one === number)?.tried, id), false, 'it has not left yet');
  // Nobody here has made 180 g of it, so there is nothing to go back to.
  assert.doesNotMatch(await contents(), /Původně/);
  return id;
}
const byOtherPhone = async ({ id, ...before }) => {
  const [schnitzel, salad] = before.items;
  await api('PUT', `/entries/${id}`, { ...before, items: [Object.fromEntries(Object.entries(schnitzel).map(([name, value]) => [name, typeof value === 'number' ? value * 0.9 : value])), salad] });
  await online();
};
const byEditor = async ({ id }) => {
  await page.getByRole('link', { name: 'Upravit' }).first().click();
  await page.getByLabel('Gramy').first().fill('180');
  await button('Uložit', { exact: true }).click();
  await until(async () => assert.equal((await gramsOf(id))[0], 180));
  await settled();
  await go(`/entries/${day()}/${id}`);
};

for (const [who, weighElsewhere] of [['another phone', byOtherPhone], ['the editor', byEditor]]) {
  for (const [wanted, which] of [[200, 'the first one'], [150, 'a new one']]) {
    await test(`a change waits and ${who} has made another weight: ${which} confirmed over it holds`, async () => {
      const id = await behindSlow(weighElsewhere);
      await open('smažený řízek');
      assert.equal(await spoken(), '180 g');
      await type(wanted);
      await save();
      await isSent();
      assert.deepEqual(await gramsOf(id), [wanted, 187]);
      await settled();
      assert.equal(await page.getByText('Jídlo se mezitím změnilo').count(), 0);
      assert.match(await contents(), /Původně 180 g/);
    });
  }
}

await test('the way back is offered only for the food that this phone has weighed', async () => {
  const roll = item('rohlík', 50, 140, 4, 28, 1, 1);
  const double = Object.fromEntries(Object.entries(roll).map(([name, value]) => [name, typeof value === 'number' ? value * 2 : value]));
  // Also when it is just as heavy as the other one is.
  for (const grams of [25, 100]) {
    const { id } = await addEntry(0, '00:02', 'lunch', 'Rohlíky', [roll, double, SALAD]);
    await openEntry(id);
    await food('rohlík').first().click();
    await type(grams);
    await save();
    await weighs(id, [grams, 100, 187]);
    await isSent();
    const now = await entry(id);
    await api('PUT', `/entries/${id}`, { ...now, items: now.items.slice(1) });
    await fresh();
    await openEntry(id);
    assert.match(await contents(), /rohlík\s+100 g/);
    assert.doesNotMatch(await contents(), /Původně/);
  }
});

await test('a part of the portion on its way under the sheet: so much was eaten as the sheet said', async () => {
  for (const [how, isWaitedFor] of [['slow', true], ['slow', false], ['lose', false]]) {
    const { id } = await lunch();
    await openEntry(id);
    network.rule('PUT', PUT(id), how, 1, 1000);
    await button('půlka porce').click();
    await open('smažený řízek');
    if (isWaitedFor) {
      // Nobody has said another weight yet, so it is the present one.
      await until(async () => assert.equal(await spoken(), '100 g'));
      assert.equal(await slider().getAttribute('max'), '250');
    }
    await type(150);
    assert.equal(await text('.amount-item'), '360 kcal, až 20 g tuku');
    await save();
    await until(async () => {
      const { portion, items: [schnitzel] } = await entry(id);
      assert.deepEqual([portion, schnitzel.grams, schnitzel.kcal, schnitzel.fat_high], [0.5, 150, 360, 20.3]);
    }, 40_000);
    await isSent();
    await settled();
    assert.match(await contents(), /150 g, 360 kcal/);
  }
});

await test('another part of the portion waits until the weight is there', async () => {
  const { id } = await lunch();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 150);
  await button('půlka porce').click();
  await page.getByText('Nejdřív se musí odeslat změna množství, porci změň potom.').waitFor();
  await back();
  await isSent();
  await settled();
  await button('půlka porce').click();
  await weighs(id, [75, 93.5]);
});

await test('the sheet follows the meal, and says when the food is not there any more', async () => {
  const { id, ...before } = await lunch();
  const [schnitzel, salad] = before.items;
  await openEntry(id);
  await open('smažený řízek');
  const { revision } = await api('PUT', `/entries/${id}`, { ...before, items: [heavier(schnitzel), salad] });
  await online();
  await until(async () => assert.equal(await spoken(), '250 g'));
  await type(150);
  const wrong = item('jiný řízek', 200, 300, 40, 10, 9, 11);
  await api('PUT', `/entries/${id}`, { ...before, revision, items: [wrong, salad] });
  await online();
  await until(async () => assert.match(await text('.amount-item'), /Jídlo se mezitím změnilo\. Zavři to a\s+podívej se na něj\./));
  assert.equal(await slider().isDisabled(), true);
  await dialogButton('Uložit').click();
  await page.locator('dialog [role=alert]').getByText('Jídlo se mezitím změnilo').waitFor();
  await dialogButton('Zrušit').click();
  await noDialog();
  assert.deepEqual(await gramsOf(id), [200, 187]);
  // And a deleted one closes it.
  await open('jiný řízek');
  await api('DELETE', `/entries/${id}`);
  await online();
  await noDialog();
  await page.getByText('Tenhle záznam už neexistuje.').waitFor();
});

await test('the same name is not the same food', async () => {
  const [lean, fat] = [item('rohlík', 50, 140, 4, 28, 1, 1), item('rohlík', 50, 260, 4, 20, 18, 20)];
  const rolls = await addEntry(0, '00:02', 'lunch', 'Rohlíky', [lean, fat]);
  await openEntry(rolls.id);
  network.down = true;
  await food('rohlík').first().click();
  await type(25);
  await save();
  await api('PUT', `/entries/${rolls.id}`, { ...rolls, items: [rolls.items[1]] });
  await back();
  await page.getByText(CHANGED).waitFor({ timeout: 40_000 });
  const [left] = (await entry(rolls.id)).items;
  assert.deepEqual([left.grams, left.fat_high], [50, 20]);
  await button('Zahodit', { exact: true }).click();
  await isSent();

  // And neither is another name with the same values.
  const { id, ...before } = await lunch();
  await openEntry(id);
  network.down = true;
  await change('smažený řízek', 150);
  await api('PUT', `/entries/${id}`, { ...before, items: [{ ...before.items[0], name: 'smažený sýr' }, before.items[1]] });
  await back();
  await page.getByText(CHANGED).waitFor({ timeout: 40_000 });
  assert.deepEqual(await gramsOf(id), [200, 187]);
});

await test('an own food with other values counts by these', async () => {
  const granola = (fat) => ({ name: 'Granola', per_100: { kcal: 450, protein: 10, carbs: 60, fat, fiber: 7 }, unit: 'g', flags: [] });
  const former = await api('POST', '/foods', granola(10));
  const { id } = await api('POST', '/entries', { key: newKey(), date: day(), time: '00:04', meal: 'breakfast', title: 'Miska', items: [{ food_id: former.id, grams: 50 }] });
  await openEntry(id);
  await change('Granola', 80);
  await isSent();
  await api('DELETE', `/foods/${former.id}`);
  const right = await api('POST', '/foods', granola(30));
  await api('PUT', `/entries/${id}`, { ...await entry(id), items: [{ food_id: right.id, grams: 50 }] });
  await fresh();
  await openEntry(id);
  assert.doesNotMatch(await contents(), /Původně/);
  await open('Granola');
  await type(100);
  assert.equal(await text('.amount-item'), '450 kcal, 30 g tuku');
  await save();
  await weighs(id, [100]);
  const [{ fat_high, source }] = (await entry(id)).items;
  assert.deepEqual([fat_high, source], [30, 'own_food']);
});

await test('a refused change does not count on the screen', async () => {
  const { id } = await lunch();
  await openEntry(id);
  const before = await text('.impact');
  network.rule('PUT', PUT(id), 'refuse', 1);
  await change('smažený řízek', 50);
  await button('Zahodit', { exact: true }).waitFor();
  assert.match(await contents(), /200 g, 480 kcal/);
  assert.doesNotMatch(await contents(), /Původně/);
  assert.equal(await text('.impact'), before);
  await go('/');
  await reads(/Množství se nezměnilo, otevři jídlo/, '.meals');
  assert.match(await text('.meals'), /42 g/);
});

await test('at a half: no more than the whole can weigh, and the way back stays after another change', async () => {
  const { id } = await lunch();
  await openEntry(id);
  await button('půlka porce').click();
  await weighs(id, [100, 93.5]);
  await settled();
  await open('smažený řízek');
  await type(4000);
  await dialogButton('Uložit').click();
  await page.getByText(/Napiš číslo větší než nula, nejvýš 2\s?500\sg\./).waitFor();
  await type(37);
  await save();
  await weighs(id, [37, 93.5]);
  await isSent();
  await api('PUT', `/entries/${id}`, { ...await entry(id), title: 'Nedělní oběd' });
  await fresh();
  await openEntry(id);
  assert.match(await contents(), /Původně 100 g/);
  // The button goes away, the focus stays at the food.
  await wayBack('smažený řízek').focus();
  await page.keyboard.press('Enter');
  await weighs(id, [100, 93.5]);
  await isSent();
  await settled();
  assert.equal(await page.evaluate(() => document.activeElement.dataset.focus), 'weigh-0');
});

await test('food from a package and an own one', async () => {
  const own = await api('POST', '/foods', { name: 'Domácí granola', per_100: { kcal: 450, protein: 10, carbs: 60, fat: 18, fiber: 7 }, unit: 'g', flags: [] });
  await api('GET', `/barcodes/${YOGURT}`).catch(() => {});
  const { id, items: [, yogurt] } = await api('POST', '/entries', { key: newKey(), date: day(), time: '00:04', meal: 'breakfast', title: 'Miska', items: [{ food_id: own.id, grams: 50 }, { code: YOGURT, grams: 150 }] });
  await openEntry(id);
  await change('Domácí granola', 80);
  await change(yogurt.name, 300);
  await weighs(id, [80, 300]);
  const [granola, more] = (await entry(id)).items;
  assert.deepEqual([granola.kcal, granola.fat, granola.source], [360, 14.4, 'own_food']);
  assert.deepEqual([more.code, more.source], [yogurt.code, yogurt.source]);
  assert.ok(Math.abs(more.kcal - 2 * yogurt.kcal) <= 1);
  await isSent();
  await wayBack('Domácí granola').click();
  await wayBack(yogurt.name).click();
  await weighs(id, [50, 150]);
});

await test('nothing is offered where no weight is known or can be changed', async () => {
  const salad = await addEntry(0, '00:02', 'lunch', 'Salát', [SALAD]);
  await api('POST', `/entries/${salad.id}/added-fat`, { revision: salad.revision, grams: 5 });
  await api('PUT', `/entries/${salad.id}`, { ...await entry(salad.id), unknown: ['zálivka'] });
  await openEntry(salad.id);
  assert.equal(await page.locator('.items .item-open').count(), 1);
  assert.match(await contents(), /tuk navíc[^]*zálivka/);

  const { id, revision } = await found();
  await openEntry(id);
  await page.locator('.items .item-open').first().waitFor();
  await api('POST', `/entries/${id}/analyse`, { revision, correction: 'bylo to na másle' });
  await fresh();
  await go(`/entries/${day()}/${id}`);
  await page.getByText('Opravuje se').waitFor();
  assert.equal(await page.locator('.items .item-open').count(), 0);
  assert.doesNotMatch(await contents(), /Nesedí váha/);
  await page.locator('.items .item-open').first().waitFor();
});

await test('dragged by a thumb nothing else moves, and everything is large enough', async () => {
  const { id } = await lunch();
  for (const [width, height, size] of [[402, 874, ''], [320, 568, ''], [320, 568, '212.5%']]) {
    await page.setViewportSize({ width, height });
    await openEntry(id);
    await page.evaluate((wanted) => { document.documentElement.style.fontSize = wanted; }, size);
    const row = await food('smažený řízek').boundingBox();
    assert.ok(row.height >= 44, `${row.height}`);
    await open('smažený řízek');
    await settled();
    for (const one of [slider(), exact(), button('Ubrat 5 g'), button('Přidat 5 g'), dialogButton('Uložit'), dialogButton('Zrušit')]) {
      const box = await one.boundingBox();
      assert.ok(box.height >= 44 && box.width >= 44 && box.x >= 0 && box.x + box.width <= width, JSON.stringify(box));
    }
    const box = await slider().boundingBox();
    assert.ok(box.y >= 0 && box.y + box.height <= height, 'the slider is there without scrolling');
    // Not where the phone takes a swipe for the way back.
    assert.ok(box.x >= 30, `${box.x}`);
    assert.equal(await slider().evaluate((input) => getComputedStyle(input).touchAction), 'none');
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    const at = (grams) => box.x + 22 + (box.width - 44) * (grams - 50) / 450;
    const y = box.y + box.height / 2;
    const scrolled = await page.evaluate(() => scrollY);
    if (engine === 'chromium') {
      const phone = await context.newCDPSession(page);
      const touch = (type, x, up = 0) => phone.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y: y - up }] });
      await touch('touchStart', at(200));
      // As a thumb goes, not only aside.
      for (let step = 1; step <= 10; step++) await touch('touchMove', at(200 - 14 * step), 4 * step);
      await touch('touchEnd');
      await phone.detach();
    } else {
      await page.mouse.move(at(200), y);
      await page.mouse.down();
      await page.mouse.move(at(60), y, { steps: 10 });
      await page.mouse.up();
    }
    assert.equal(await spoken(), '60 g');
    // What is said over it has changed meanwhile.
    assert.ok(Math.abs((await slider().boundingBox()).y - box.y) < 1, 'the slider stays under the thumb');
    assert.equal(await page.evaluate(() => scrollY), scrolled);
    await dialogButton('Zrušit').click();
    await dialogButton('Zahodit').click();
    await noDialog();
  }
  await page.evaluate(() => { document.documentElement.style.fontSize = ''; });
  await page.setViewportSize({ width: 402, height: 874 });
});

await end();
