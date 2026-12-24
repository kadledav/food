// What a meal consists of, rewritten by hand: an entry of the diary, a new
// one, or an own meal. All three look the same.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, h, notice } from '../dom.js';
import { asStored, rewrite } from '../eating.js';
import { flagsField } from '../flags.js';
import { field, form } from '../form.js';
import { now, onDay } from '../format.js';
import { itemsField } from '../items.js';
import { mealToMend, sendMended } from '../mending.js';
import { meetPerson, onDiet } from '../person.js';
import { dropDraft, keepDraft, leftDraft, ready } from '../queue.js';
import { loadRepertoire, offers, ownMeal } from '../repertoire.js';
import { Changed, holds, orGone, pick, saveOver } from '../saved.js';
import { whenChoice } from '../when.js';
import { forgetWritten } from '../written.js';

/** So long after the last letter it is kept. */
const PAUSE_MS = 250;

/**
 * `food` is {title, flags, items}, `save` gets the new one and resolves to the
 * address where to go. `intro` stands over the fields, `more` between the name
 * and the items, `unsaved` says that `food` was left half-written. Returns {element, choose,
 * content}, `content` gives `food` as it is now, for later.
 */
function editor({ heading, food, unsaved = false, intro = null, more = null, end = null, back, save, guard }) {
  const title = h('input', { id: 'meal-title', maxlength: 100, autocomplete: 'off', value: food.title, placeholder: 'podle první položky' });
  const flags = onDiet() || food.flags?.length ? flagsField(food.flags) : null;
  const items = itemsField(food.items, { offers, added: (item) => flags?.add(item.flags) });
  const state = () => JSON.stringify([title.value.trim(), flags?.read()]);
  const before = state();
  guard(async () => (!unsaved && !items.changed() && state() === before)
    || confirmed('Odejít bez uložení?', 'Změny ještě nejsou uložené.', 'Odejít', 'Zůstat'));
  const element = form({ button: 'Uložit', busy: 'Ukládám…', back: h('a', { class: 'button', href: back }, 'Zpět'), onsubmit: async () => {
    const consists = items.read();
    const address = await save({ title: title.value.trim() || items.names()[0], flags: flags ? flags.read() : food.flags, items: consists });
    guard(null);
    location.replace(address);
  } },
  field('Název jídla', title),
  more,
  h('section', {}, h('h2', {}, 'Z čeho se skládá'), items.element),
  flags && h('section', {}, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element));
  element.classList.add('editor');
  return {
    choose: items.choose,
    content: () => ({ title: title.value, flags: flags ? flags.read() : food.flags, items: items.state() }),
    element: h('section', { class: 'plain-page' }, h('h1', {}, heading), intro, element, end),
  };
}

/** What can be added is only a help: without a signal the last known is offered. */
const prepare = () => Promise.all([meetPerson(), loadRepertoire()]).catch((problem) => {
  if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
});

export async function editEntry({ date, id, session, guard }) {
  const find = (day) => day?.entries.find((one) => one.id === id);
  let shown = find(diary.knownDay(date)) ?? find(await diary.loadDay(date, session().today));
  if (!shown) throw new api.ApiError('Tenhle záznam už neexistuje.', 404);
  await prepare();
  const address = `#/zaznam/${date}/${id}`;
  return editor({
    heading: shown.items.length > 0 ? 'Upravit jídlo' : 'Zapsat hodnoty ručně',
    food: { ...shown, title: shown.title || shown.analysis?.note?.slice(0, 100) || '' },
    back: address,
    guard,
    save: async (food) => {
      const { revision, time, meal } = shown;
      try {
        await diary.change(() => rewrite(id, revision, { date, time, meal, ...food }));
      } catch (problem) {
        if (problem instanceof Changed) shown = problem.stored;
        throw problem;
      }
      return address;
    },
  }).element;
}

/** A meal written by hand, without the model. What is filled in is kept in the phone all the time. */
export async function newEntry({ date, guard, signal, restart }) {
  await prepare();
  let draft = await leftDraft('hand');
  const left = draft?.content;
  const when = whenChoice(left?.when ?? (date === now().date ? now() : { date }));

  // One change of the draft after another, so that the last one stays.
  let keeping = Promise.resolve();
  let timer = 0;
  let kept = '';
  const content = () => ({ ...screen.content(), when: when.state() });
  const keepNow = () => {
    clearTimeout(timer);
    const text = JSON.stringify(content());
    if (text === kept || signal.aborted) return keeping;
    kept = text;
    keeping = keeping.then(async () => { draft = await keepDraft({ kind: 'hand', content: JSON.parse(text) }, draft); });
    return keeping;
  };
  const keepSoon = () => {
    clearTimeout(timer);
    timer = setTimeout(keepNow, PAUSE_MS);
  };
  const drop = async () => {
    clearTimeout(timer);
    await keeping;
    if (draft) await dropDraft(draft);
    draft = null;
  };

  const startOver = async () => {
    if (!await confirmed('Začít znovu?', 'Rozepsané jídlo se smaže.', 'Začít znovu', 'Nechat')) return;
    await drop();
    await restart();
  };

  const screen = editor({
    heading: 'Zapsat ručně',
    intro: (left?.title.trim() || left?.items.length > 0) && h('p', { class: 'resumed' }, 'Pokračuješ v rozepsaném jídle.',
      h('button', { type: 'button', class: 'link', onclick: startOver }, 'Začít znovu')),
    food: left ?? { title: '', flags: null, items: [] },
    unsaved: left !== undefined,
    more: when.element,
    back: dayAddress(date),
    guard: (ask) => guard(ask && (async () => {
      const leaves = await ask();
      if (leaves) await drop();
      return leaves;
    })),
    save: async (food) => {
      const wanted = { ...when.read(), ...food };
      // The key of the draft goes along, so it is written once also after a reload.
      await keepNow();
      let entry = await api.addEntry({ key: draft.key, ...wanted });
      // An earlier try got there, with what was filled in at that time.
      if (!holds(entry, asStored(wanted))) entry = await rewrite(entry.id, entry.revision, wanted);
      await drop();
      forgetWritten();
      diary.add(entry);
      notice(`Zapsáno ${onDay(entry.date, now().date)}.`);
      return dayAddress(entry.date);
    },
  });
  kept = JSON.stringify(content());
  for (const type of ['input', 'change', 'click']) screen.element.addEventListener(type, keepSoon);
  document.addEventListener('visibilitychange', () => { if (document.hidden) keepNow(); }, { signal });
  // There is nothing to look at before the first food.
  if (!left?.items.length) setTimeout(() => screen.choose().then(keepNow));
  return screen.element;
}

/** What the server knows about its sum, null when that is not known here. */
const totalsOf = (items) => (items.every((item) => item.fat_high !== undefined)
  ? Object.fromEntries(['kcal', 'protein', 'carbs', 'fat', 'fat_high', 'fiber'].map((name) => [name, items.reduce((sum, item) => sum + item[name], 0)])) : null);

/** A meal that the server did not take as it was. Until it is saved it stays as it is. */
export async function mendEntry({ key, guard }) {
  await Promise.all([prepare(), ready()]);
  const meal = await mealToMend(key);
  if (!meal) throw new api.ApiError('Tohle jídlo už na opravu nečeká.', 404);
  const when = whenChoice(meal.moment);
  return editor({
    heading: 'Upravit jídlo',
    intro: meal.guessed && h('p', { class: 'hint' }, 'Hodnoty jsou za celé jídlo. Kolik gramů to bylo, se už neví, 100 g je jen odhad.'),
    food: meal,
    more: when.element,
    back: dayAddress(meal.moment.date),
    guard,
    save: async (food) => {
      const moment = when.read();
      if (!await sendMended(key, { food, moment, totals: totalsOf(food.items) })) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.');
      return dayAddress(moment.date);
    },
  }).element;
}

export async function editMeal({ id, guard }) {
  await prepare();
  const missing = 'Tohle jídlo už mezi tvými není.';
  let meal = ownMeal(id);
  if (!meal) throw new api.ApiError(missing, 404);
  const remove = async () => {
    if (!await confirmed('Smazat z mých jídel?', 'Co je zapsané v jídelníčku, zůstane.', 'Smazat', 'Nechat')) return;
    await api.removeMeal(id).catch(orGone);
    guard(null);
    location.replace('#/znovu');
    notice('Jídlo je smazané.');
  };
  return editor({
    heading: 'Moje jídlo',
    food: meal,
    back: '#/znovu',
    guard,
    end: h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat z mých jídel')),
    save: async (food) => {
      const { revision } = meal;
      try {
        await saveOver({
          revision,
          sent: asStored(food),
          save: () => api.changeMeal(id, { revision, ...food }),
          load: async () => pick(await api.meals(), id, missing),
        });
      } catch (problem) {
        if (problem instanceof Changed) meal = problem.stored;
        throw problem;
      }
      return '#/znovu';
    },
  }).element;
}
