// Another phone changes the thing that is just being tapped: the tap is about
// what was drawn under it, so it never does the same to what has taken its place.

import assert from 'node:assert/strict';

import { day, sleep, until } from '../lib/time.mjs';
import { item, newKey, start } from '../lib/world.mjs';

const w = await start({ analysisDelay: 0.3, beforeEach: 'startOver' });
const { page, network, test, end, api, entries, addEntry, answered, go, openEntry, button, dialogButton, reads, settled, ask, online, onAnotherPhone } = w;

const SCHNITZEL = item('smažený řízek', 200, 480, 38, 24, 22, 27, 2);
const SALAD = item('bramborový salát', 187, 260, 5, 30, 12, 15, 3);
const CUCUMBER = item('okurka', 120, 18, 1, 3, 0, 0, 1);
const CHANGED = /^Záznam se mezitím změnil\. Tady je, jak vypadá teď\.$/;
const entry = (id) => api('GET', `/entries/${id}`);
const weights = async (id) => (await entry(id)).items.map(({ name, grams }) => `${name} ${grams}`);
const isThrough = () => until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('amount', 'fat').length), 0));
const isSaid = (words) => reads(words, '#notice');
const noSheet = async () => assert.equal(await page.locator('dialog[open]').count(), 0);

const lunch = async (items = [SCHNITZEL, SALAD, CUCUMBER]) => {
  const { id } = await addEntry(0, '00:02', 'lunch', 'Řízek se salátem', items);
  await openEntry(id);
  return id;
};
/** A change made here as from its sheet: another amount of the first food, or an added fat. It waits for `ms` on its way. */
const change = async (id, { grams = 150, fat = null, ms = 1500 } = {}) => {
  const rule = network.rule('GET', new RegExp(`/entries/${id}$`), 'slow', 1, ms);
  await page.evaluate(async ([number, wanted, added]) => {
    const [{ setGrams }, { setFat }, { knownEntry }] = await Promise.all([import('/js/weighed.js'), import('/js/added-fat.js'), import('/js/diary.js')]);
    if (added === null) setGrams(knownEntry(number), 0, wanted);
    else setFat(knownEntry(number), added);
  }, [id, grams, fat]);
  await until(() => assert.equal(rule.hits, 1));
  await sleep(100);
};
const press = async (locator) => {
  await locator.scrollIntoViewIfNeeded();
  await locator.hover();
  await page.mouse.down();
};
const food = (name) => button(new RegExp(`^${name} `));
/** Another amount of the food, typed in its sheet that stays open. */
const type = async (name, grams) => {
  await food(name).click();
  await page.getByLabel('Gramy', { exact: true }).fill(String(grams));
};
const save = () => dialogButton('Uložit');

await onAnotherPhone({ serviceWorkers: 'block' }, async (other) => {
  /** Opens the meal in the editor of the other phone. Returns what saves it there without the salad. */
  const withoutSalad = async (id) => {
    await go(`/zaznam/${day()}/${id}/upravit`, other);
    await button('Odebrat bramborový salát', {}, other).click();
    return async () => {
      await button('Uložit', { exact: true }, other).click();
      await until(async () => assert.equal((await entry(id)).items.length, 2));
    };
  };
  /** The own change gets through, and with its answer the meal without the salad; the finger is on `target` all the time. */
  const tapMeanwhile = async (id, target, removes) => {
    await change(id);
    await removes();
    await press(target);
    await isThrough();
    assert.match(await page.locator('.items').first().innerText(), /bramborový salát/, 'the drawing waits');
    await page.mouse.up();
  };

  for (const [name, prepare, target, check] of [
    ['"Uložit" of an amount', () => type('bramborový salát', 90), save, async () => {
      await page.locator('dialog .error').getByText('Jídlo se mezitím změnilo.').waitFor();
    }],
    ['"Vrátit" of an amount', async (id) => {
      await type('bramborový salát', 90);
      await save().click();
      await until(async () => assert.equal((await entry(id)).items[1].grams, 90));
      await isThrough();
    }, () => button('Vrátit množství: bramborový salát'), () => isSaid(CHANGED)],
    ['a food', null, () => food('bramborový salát'), async () => {
      await isSaid(CHANGED);
      await noSheet();
    }],
    ['a portion', null, () => button('půlka porce'), async (id) => {
      await isSaid(CHANGED);
      assert.equal((await entry(id)).portion, 1);
    }],
    ['a sentence', async () => {
      await button('Opravit', { exact: true }).click();
      await page.getByLabel('Napiš, co je jinak').fill('jen půl');
    }, () => dialogButton('Opravit větou'), async (id) => {
      await page.locator('dialog .error').getByText('Záznam se mezitím změnil.').waitFor();
      assert.equal((await entry(id)).analysis, null);
    }],
    ['"Smazat záznam"', null, () => button('Smazat záznam'), async (id) => {
      await isSaid(CHANGED);
      assert.match(page.url(), new RegExp(`/${id}$`));
    }],
    ['"Zapsat znovu teď"', null, () => button('Zapsat znovu teď'), async () => {
      await isSaid(CHANGED);
      assert.equal((await entries()).length, 1);
    }],
    ['"Zbylo na zítra"', null, () => button('Zbylo na zítra'), async () => {
      await isSaid(CHANGED);
      await noSheet();
    }],
  ]) await test(`${name} is about the meal that was drawn, not about another one`, async () => {
    const id = await lunch();
    await prepare?.(id);
    const removes = await withoutSalad(id);
    await tapMeanwhile(id, target(), removes);
    await check(id);
    // The other food is as it was, also after all that could be sent.
    await sleep(500);
    await isThrough();
    assert.deepEqual(await weights(id), ['smažený řízek 150', 'okurka 120']);
    // And what is there now can be seen.
    await until(async () => assert.doesNotMatch(await page.locator('.items').first().innerText(), /salát/));
  });

  await test('of two same foods the one that was tapped', async () => {
    const roll = item('rohlík', 50, 140, 4, 28, 1, 1);
    const double = Object.fromEntries(Object.entries(roll).map(([name, value]) => [name, typeof value === 'number' ? value * 2 : value]));
    const id = await lunch([SCHNITZEL, roll, double]);
    await go(`/zaznam/${day()}/${id}/upravit`, other);
    await button('Odebrat rohlík', {}, other).first().click();
    await food('rohlík').first().click();
    await page.getByLabel('Gramy', { exact: true }).fill('70');
    await change(id);
    await button('Uložit', { exact: true }, other).click();
    await until(async () => assert.equal((await entry(id)).items.length, 2));
    await press(save());
    await isThrough();
    await page.mouse.up();
    await page.locator('dialog .error').getByText('Jídlo se mezitím změnilo.').waitFor();
    await sleep(500);
    assert.deepEqual(await weights(id), ['smažený řízek 150', 'rohlík 100']);
  });

  await test('a portion that waited for an own change is not chosen for another meal', async () => {
    const id = await lunch();
    const removes = await withoutSalad(id);
    await change(id, { fat: 10 });
    await removes();
    // Without any finger: the change is just being sent, so the portion waits for it.
    await button('půlka porce').click();
    await isThrough();
    await isSaid(CHANGED);
    assert.equal((await entry(id)).portion, 1);
  });

  await test('a dish of an answer that is another one now', async () => {
    await ask('abc');
    const [{ id }] = await api('GET', '/queries');
    await go(`/dotaz/${id}`, other);
    await other.getByLabel('Poznámka pro rozbor').fill('dlouhy listek');
    const [before] = (await api('GET', `/queries/${id}`)).dishes;
    await button('Zkusit přesněji', {}, other).click();
    await until(async () => assert.equal((await answered(id)).analysis.note, 'dlouhy listek'));
    assert.notEqual((await answered(id)).dishes[0].title, before.title);
    await press(button('Dám si tohle'));
    await online();
    await settled();
    await page.mouse.up();
    await isSaid(/^Dotaz se mezitím změnil\. Tady je, jak vypadá teď\.$/);
    await noSheet();
    await page.locator('.dishes').waitFor();
    assert.equal((await entries()).length, 0);
  });

  await test('a recipe that is another one now', async () => {
    const pot = { title: 'Polévka', portions: 4, flags: [], cooked_grams: null, unknown: [], items: [item('zelenina', 400, 200, 8, 40, 4)] };
    const made = await api('POST', '/meals', { key: newKey(), ...pot });
    await go(`/moje/${made.id}/kolik`);
    await go(`/moje/${made.id}`, other);
    await button('Odebrat zelenina', {}, other).waitFor();
    await other.getByLabel('Gramy').first().fill('800');
    await button('Uložit', { exact: true }, other).click();
    await until(async () => assert.equal((await api('GET', '/meals')).find(({ id }) => id === made.id).items[0].grams, 800));
    await press(button('Zapsat', { exact: true }));
    await online();
    await settled();
    await page.mouse.up();
    await isSaid(/^Tohle jídlo se mezitím změnilo\. Tady je, jak vypadá teď\.$/);
    assert.equal((await entries()).length, 0);
    // The next tap is about what is there now.
    await button('Zapsat', { exact: true }).click();
    await until(async () => assert.equal((await entries())[0]?.items[0].grams, 200));
  });
});

await test('only an own change got through: every tap does its work', async () => {
  for (const [what, target, check] of [
    [{}, () => button('půlka porce'), async (id) => assert.deepEqual([(await entry(id)).portion, (await weights(id))[0]], [0.5, 'smažený řízek 75'])],
    [{ fat: 10 }, () => button('půlka porce'), async (id) => assert.deepEqual([(await entry(id)).portion, (await entry(id)).items.at(-1).grams], [0.5, 5])],
    [{ grams: 133.3 }, () => button('Zapsat znovu teď'), async () => assert.equal((await entries()).length, 2)],
    [{ fat: 7 }, () => button('Zapsat znovu teď'), async () => assert.equal((await entries()).length, 2)],
    [{ grams: 33 }, () => button('Smazat záznam'), async () => assert.equal((await entries()).length, 0)],
  ]) {
    for (const { id } of await entries()) await api('DELETE', `/entries/${id}`);
    const id = await lunch();
    await change(id, { ...what, ms: 600 });
    await press(target());
    await isThrough();
    await page.mouse.up();
    await until(() => check(id), 20_000);
    await go('/x');
  }
});

await test('the amount in an open sheet holds although an own change of another food got through', async () => {
  const id = await lunch();
  await type('bramborový salát', 90);
  await change(id, { ms: 600 });
  await press(save());
  await isThrough();
  await page.mouse.up();
  await until(async () => assert.deepEqual(await weights(id), ['smažený řízek 150', 'bramborový salát 90', 'okurka 120']));
});

await test('"Vrátit" of what was written is not for what was written since', async () => {
  const { id: soup } = await addEntry(-1, '12:00', 'lunch', 'Polévka', [CUCUMBER]);
  const { id: roll } = await addEntry(-1, '08:00', 'breakfast', 'Rohlík', [SALAD]);
  const again = (id, title) => page.evaluate(async ([source, name]) => {
    const [{ writeAgain }, { now }] = await Promise.all([import('/js/written.js'), import('/js/format.js')]);
    await writeAgain({ source: { entry: source }, title: name, totals: { kcal: 18, fat: 0, fat_high: 0 }, moment: now() });
  }, [id, title]);
  await go('/');
  await again(soup, 'Polévka');
  await until(async () => assert.equal((await entries()).length, 1));
  const undo = button('Vrátit: Polévka');
  await undo.waitFor();
  await settled();
  await press(undo);
  await again(roll, 'Rohlík');
  await until(async () => assert.equal((await entries()).length, 2));
  await page.mouse.up();
  await isSaid(/^Mezitím se zapsalo něco jiného\.$/);
  await button('Vrátit: Rohlík').waitFor();
  await sleep(500);
  assert.equal((await entries()).length, 2);
});

await test('"Vrátit" of what the server refuses under the finger', async () => {
  const { id } = await addEntry(-1, '12:00', 'lunch', 'Polévka', [CUCUMBER]);
  await go('/');
  network.down = true;
  await page.evaluate(async (source) => {
    const [{ writeAgain }, { now }] = await Promise.all([import('/js/written.js'), import('/js/format.js')]);
    await writeAgain({ source: { entry: source }, title: 'Polévka', totals: { kcal: 18, fat: 0, fat_high: 0 }, moment: now() });
  }, id);
  await page.locator('.just-written').getByText('Zapíše se později').waitFor();
  await press(button('Vrátit: Polévka'));
  network.clear();
  network.rule('POST', /\/copy$/, 'refuse', 9);
  await online();
  const states = () => page.evaluate(async () => (await import('/js/queue.js')).unsent('again').map(({ state }) => state));
  await until(async () => assert.deepEqual(await states(), ['refused']));
  await page.mouse.up();
  await until(async () => assert.deepEqual(await states(), []));
});

// Deleting what is just being sent: it is decided by what it is when the person says so.

/** Writes `title` like an earlier meal; it waits behind the one before it. */
const writeLike = async (title, offset = 0) => {
  const { id } = await addEntry(-1, '12:00', 'lunch', title, [CUCUMBER]);
  await page.evaluate(async ([source, name, date]) => {
    const [{ writeAgain }, { now }] = await Promise.all([import('/js/written.js'), import('/js/format.js')]);
    await writeAgain({ source: { entry: source }, title: name, totals: { kcal: 18, fat: 0, fat_high: 0 }, moment: { ...now(), date } });
  }, [id, title, day(offset)]);
};
const titles = async () => (await entries()).map(({ title }) => title).sort();
const row = (title) => page.locator('.queued').filter({ hasText: title });
const isSent = () => until(async () => assert.equal(await page.evaluate(async () => (await import('/js/queue.js')).unsent('again', 'dish', 'trouble', 'question', 'takeback').length), 0), 30_000);
/** Two meals, the first one a while on its way, and a finger on "Smazat" of the other one, which has never left the phone. */
const pressBehind = async (offset = 0) => {
  await go('/');
  const rule = network.rule('POST', /\/copy$/, 'slow', 1, 2500);
  await writeLike('Polévka');
  await until(() => assert.equal(rule.hits, 1));
  await writeLike('Rohlík', offset);
  await row('Rohlík').waitFor();
  await press(row('Rohlík').getByRole('button', { name: 'Smazat' }));
};

await test('a meal whose sending starts under the finger is not deleted without a word', async () => {
  await pressBehind();
  const rule = network.rule('POST', /\/copy$/, 'slow', 1, 2500);
  await until(() => assert.equal(rule.hits, 1));
  await page.mouse.up();
  await page.getByRole('heading', { name: 'Smazat jídlo?' }).waitFor();
  await page.locator('dialog').getByText('Možná už na server dorazilo').waitFor();
  await dialogButton('Nechat').click();
  await isSent();
  assert.deepEqual(await titles(), ['Polévka', 'Rohlík']);
});

await test('a meal that is sent under the finger is deleted, and it can be brought back', async () => {
  await pressBehind();
  await until(async () => assert.equal((await entries()).length, 2));
  await settled();
  await page.mouse.up();
  await page.locator('.deleted').getByText('Rohlík').waitFor();
  await noSheet();
  await button('Vrátit: Rohlík').click();
  await isSent();
  assert.deepEqual(await titles(), ['Polévka', 'Rohlík']);
});

await test('a meal that never left the phone is thrown away at once, and it can be brought back', async () => {
  await pressBehind();
  await page.mouse.up();
  await page.locator('.just-written').getByText('Zahozeno Rohlík').waitFor();
  await noSheet();
  await button('Vrátit: Rohlík').click();
  await isSent();
  assert.deepEqual(await titles(), ['Polévka', 'Rohlík']);
});

await test('a meal of another day, which has no place for a way back here: asked, or brought back from today', async () => {
  await pressBehind(-2);
  await until(async () => assert.equal((await entries(-2)).length, 1));
  await settled();
  await page.mouse.up();
  await page.getByRole('heading', { name: 'Smazat jídlo?' }).waitFor();
  await dialogButton('Smazat').click();
  await until(async () => assert.equal((await entries(-2)).length, 0), 30_000);
  await isSent();
  await pressBehind(-2);
  await page.mouse.up();
  await page.locator('.just-written').getByText('Zahozeno Rohlík').waitFor();
  await button('Vrátit: Rohlík').click();
  await isSent();
  assert.equal((await entries(-2)).length, 1);
});

await test('what gets to the server while the person is asked is deleted as they say', async () => {
  const { id: known } = await addEntry(-1, '12:00', 'lunch', 'Polévka', [CUCUMBER]);
  for (const [what, write, title, left] of [
    ['a meal', () => writeLike('Rohlík'), 'Smazat jídlo?', async () => (await entries()).length],
    ['a trouble', () => page.evaluate(async () => {
      const [{ writeTrouble }, { now }] = await Promise.all([import('/js/written.js'), import('/js/format.js')]);
      await writeTrouble({ strength: 2, note: '' }, now());
    }), 'Smazat potíže?', async () => (await api('GET', `/days/${day()}`)).troubles.length],
  ]) {
    await go('/');
    network.down = true;
    await write();
    await page.locator('.queued').getByText('Čeká na signál').waitFor();
    await page.locator('.queued').getByRole('button', { name: 'Smazat' }).click();
    await page.getByRole('heading', { name: title }).waitFor();
    network.down = false;
    await online();
    await until(async () => assert.equal(await left(), 1, what), 30_000);
    await settled();
    await dialogButton('Smazat').click();
    await until(async () => assert.equal(await left(), 0, what), 30_000);
    await isSent();
    await until(async () => assert.doesNotMatch(await page.locator('.meals').innerText(), /Rohlík|Potíže/));
  }
  assert.equal((await entry(known)).id, known);
});

await test('a question that gets to the server while the person is asked is deleted as they say', async () => {
  await go('/');
  network.down = true;
  await w.openWords('Můžu tohle?', 'abc');
  await w.formButton('Zjistit').click();
  await page.locator('.answer').getByText('Čeká na signál').waitFor();
  await button('Smazat', { exact: true }).click();
  await page.getByRole('heading', { name: 'Smazat dotaz?' }).waitFor();
  network.down = false;
  await online();
  await until(async () => assert.equal((await api('GET', '/queries')).length, 1), 30_000);
  await settled();
  await dialogButton('Smazat').click();
  await until(async () => assert.equal((await api('GET', '/queries')).length, 0), 30_000);
  await until(() => assert.match(page.url(), /#\/$/));
  await settled();
  assert.equal(await page.locator('a[href*="/dotaz/"]').count(), 0);
});

await end();
