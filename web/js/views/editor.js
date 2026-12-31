// What a meal consists of, rewritten by hand: an entry of the diary, a new
// one, an own meal, or a recipe that was just read. All look the same.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { changesAtRest } from '../as-left.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, notice, onLeaving } from '../dom.js';
import { asStored, rewrite } from '../eating.js';
import { flagsField, flagsOfAll } from '../flags.js';
import { field, form } from '../form.js';
import { kcal, named, now, onDay, shortDay } from '../format.js';
import { itemsField } from '../items.js';
import { mealToMend, sendMended } from '../mending.js';
import { sumOf } from '../nutrients.js';
import { eatenFat, mostFat } from '../parts.js';
import { fatLimits, meetPerson, onDiet } from '../person.js';
import { ofPortion } from '../portion.js';
import { potField } from '../pot.js';
import { itemOfProduct } from '../products.js';
import { dropDraft, keepDraft, leftDraft, ready } from '../queue.js';
import { changeMeal, isRecipe, loadRepertoire, offered, offers, ownMeal, readMeals, removeMeal } from '../repertoire.js';
import { Changed, holds, pick, saveOver } from '../saved.js';
import { unknownField, withoutWords } from '../unknowns.js';
import { whenChoice } from '../when.js';
import { forgetWritten } from '../written.js';
import { settledOld } from './old-values.js';
import { overLimit } from './over-limit.js';
import { productSearch } from './products.js';
import { remembered } from './remembered.js';

/** So long after the last letter it is kept. */
const PAUSE_MS = 250;

/** Under this much fat no ingredient is worth a word. */
const LITTLE_FAT = 1;

/** What a portion of a pot is like. `parts` as from `itemsField`, `portions` null when nobody has said it. */
function potWords(parts, portions, unknown) {
  const sum = (name) => parts.reduce((before, part) => before + part[name], 0);
  const whole = { kcal: sum('kcal'), fat: sum('fat'), fat_high: sum('fat_high') };
  if (parts.length === 0 || !Object.values(whole).every(Number.isFinite)) return null;
  const one = ofPortion(whole, 1 / (portions ?? 1));
  const [fattest] = [...parts].sort((a, b) => b.fat_high - a.fat_high);
  return [
    h('p', {}, portions === null ? 'Celý hrnec má' : portions === 1 ? 'Celé to má' : 'Porce má',
      h('strong', {}, `${eatenFat(one, unknown.length > 0, fatLimits()?.meal)} tuku`), `a\u00a0${kcal(one.kcal)}.`),
    unknown.length > 0 && h('p', {}, withoutWords(unknown)),
    parts.length > 1 && fattest.fat_high > LITTLE_FAT
      && h('p', { class: 'hint' }, `Nejvíc tuku${unknown.length > 0 ? ' ze\u00a0známého' : ''} přináší ${named(fattest.name)}, ${mostFat(fattest)} z\u00a0celého hrnce.`),
  ];
}

/**
 * `food` is {title, flags, items, unknown}, `save` gets the new one and resolves to the
 * address where to go. A `pot` {portions, cooked_grams, isRead} is asked about too and goes along, as in `potField`.
 * `intro` stands over the fields, `more` between the name
 * and the items, `eaten` is what `overLimit` needs of a meal of the diary, null for one that is only prepared, `unsaved` says that `food` was left half-written. Returns {element, choose, put,
 * content}, `content` gives all of it as it is now, for later.
 */
export function editor({ heading, food, pot = null, unsaved = false, intro = null, more = null, eaten = null, end = null, back, save, guard }) {
  const title = h('input', { id: 'meal-title', maxlength: 100, autocomplete: 'off', value: food.title, placeholder: 'podle první položky' });
  const flags = onDiet() || food.flags?.length ? flagsField(food.flags, { changed: () => judge() }) : null;
  const about = h('div', { class: 'impact pot-about', role: 'status' });
  const unknown = unknownField(food.unknown ?? [], { complete: (name) => items.complete(name), changed: () => items.redraw() });
  const cooked = pot && potField(pot, { changed: () => items.redraw(), isRead: pot.isRead });
  /** From when the values are that the phone knew from before. */
  const olds = h('div', { hidden: true });
  const over = eaten && overLimit(eaten);
  const items = itemsField(food.items, {
    offers,
    productsUnder: (put, signal) => productSearch({ choose: async (product) => put(await itemOfProduct(product)), signal }),
    added: (known) => {
      flags?.add(known);
      flags?.suggest(following());
    },
    isPartly: () => unknown.read().length > 0,
    offer: (item, settle) => remembered({ items: [item], proposals: [{ ...item.better, position: 0 }] }, 0, null, settle),
    redrawn: () => {
      flags?.suggest(following());
      const all = items.unconfirmed().filter(({ areTheirs }) => !areTheirs);
      olds.hidden = all.length === 0;
      fill(olds, all.map(({ old }) => h('p', { class: 'hint' }, `Hodnoty pro ${named(old.name)} zná telefon k\u00a0${shortDay(old.asOf)}, novější se teď nepodařilo načíst.`)));
      judge();
      if (!cooked) return;
      if (items.isAnother()) cooked.forgetWeight();
      const words = potWords(items.parts(), cooked.portions(), unknown.read());
      about.hidden = !words;
      fill(about, words);
    },
  });
  const judge = () => over?.judge(items.parts(), unknown.read().length > 0, flags?.read() ?? null);
  // What is said about when it was, stands there too.
  if (over) more?.addEventListener('input', items.redraw);
  /** The flags that follow from the food: what was said about it before, and what is known about what was added since. */
  const following = () => (food.flags ? flagsOfAll([food.flags, ...items.flags({ added: true })]) : flagsOfAll(items.flags()));
  /** What the person said; when that is nothing, the server lets them follow from the items, so that they are not taken for an answer. */
  const flagsSaid = () => (flags?.isSaid() ? flags.read() : food.flags && following());
  const state = () => JSON.stringify([title.value.trim(), flagsSaid(), unknown.read(), cooked?.state()]);
  const before = state();
  guard(async () => (!unsaved && !items.changed() && state() === before)
    || confirmed('Odejít bez uložení?', 'Změny ještě nejsou uložené.', 'Odejít', 'Zůstat'));
  const element = form({ button: 'Uložit', busy: 'Ukládám…', back: h('a', { class: 'button', href: back }, 'Zpět'), note: over?.short, onsubmit: async () => {
    // First what is missing, then what is to be asked about.
    items.read();
    if (!await settledOld(items.unconfirmed(), { areFlagsSaid: flags?.isSaid() ?? false, flags: () => flags?.read() ?? following() })) return;
    const consists = items.read();
    const address = await save({
      title: title.value.trim() || items.names()[0], flags: flagsSaid(), items: consists, unknown: unknown.read(), ...cooked?.read(),
    });
    guard(null);
    location.replace(address);
  } },
  field('Název jídla', title),
  more,
  cooked?.element,
  unknown.element,
  h('section', {}, h('h2', {}, 'Z čeho se skládá'), items.element),
  cooked?.weighing,
  flags && h('section', {}, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element),
  // The last thing: the day may come later than the form is filled in, and nothing may move then.
  over?.element);
  element.classList.add('editor');
  return {
    choose: items.choose,
    put: items.put,
    content: () => ({ title: title.value, flags: flagsSaid(), items: items.state(), unknown: unknown.read(), ...cooked?.state() }),
    element: h('section', { class: 'plain-page' }, h('h1', {}, heading), intro, olds, pot && about, element, end),
  };
}

/**
 * Keeps what `screen`, one of the above, has in it while it is being written:
 * `store(content)` after each pause. Returns {now, stop}: both resolve when
 * nothing is being stored any more, after `now` all of it is.
 */
export function keepWritten(screen, content, store, signal) {
  // One change after another, so that the last one stays.
  let keeping = Promise.resolve();
  let timer = 0;
  let kept = JSON.stringify(content());
  const now = () => {
    clearTimeout(timer);
    const text = JSON.stringify(content());
    if (text === kept || signal.aborted) return keeping;
    kept = text;
    keeping = keeping.then(() => store(JSON.parse(text)));
    return keeping;
  };
  const soon = () => {
    clearTimeout(timer);
    timer = setTimeout(now, PAUSE_MS);
  };
  for (const type of ['input', 'change', 'click']) screen.element.addEventListener(type, soon);
  onLeaving(now, signal);
  return {
    now,
    stop: () => {
      clearTimeout(timer);
      return keeping;
    },
  };
}

/** What can be added is only a help: without a signal the last known is offered. */
export const prepare = () => Promise.all([meetPerson(), loadRepertoire()]).catch((problem) => {
  if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
});

export async function editEntry({ date, id, session, guard, signal }) {
  const find = (day) => day?.entries.find((one) => one.id === id);
  // Added a moment ago, it would come between what is shown and what is saved.
  await changesAtRest({ id });
  let shown = find(diary.knownDay(date)) ?? find(await diary.loadDay(date, session().today));
  if (!shown) throw new api.ApiError('Tenhle záznam už neexistuje.', 404);
  await prepare();
  // What the person sees here, whatever another window makes of it until it is saved.
  const seen = shown.added_fat && { added_fat: { grams: shown.added_fat.grams } };
  const address = `#/entries/${date}/${id}`;
  return editor({
    heading: shown.items.length > 0 ? 'Upravit jídlo' : 'Zapsat hodnoty ručně',
    food: { ...shown, title: shown.title || shown.analysis?.note?.slice(0, 100) || '' },
    back: address,
    eaten: { moment: () => ({ date, time: shown.time, meal: shown.meal }), isOwn: (entry) => entry.id === id, signal },
    guard,
    save: async (food) => {
      const { time, meal } = shown;
      try {
        await diary.change(() => rewrite(shown, { date, time, meal, ...food, ...(food.items.some(({ added }) => added) && seen) }));
      } catch (problem) {
        if (problem instanceof Changed) shown = problem.stored;
        throw problem;
      }
      return address;
    },
  }).element;
}

/**
 * A meal written by hand, without the model. What is filled in is kept in the
 * phone all the time. `first` {from, name} is a single food of `offers` to begin with, null for none.
 */
export async function newEntry({ date, first, guard, signal, restart }) {
  const prepared = prepare();
  const [begun] = await Promise.all([first && offered(first.from, first.name, prepared), prepared]);
  let draft = await leftDraft('hand');
  // Who has gone on meanwhile must not get the sheet of this screen, nor its address, over another one.
  if (signal.aborted) return null;
  const left = draft?.content;
  const when = whenChoice(left?.when ?? (date === now().date ? now() : { date }));

  /** Each time that this was sent without an answer: {date, time, title, others}, `others` were in the diary before it, null when the phone did not know that day. */
  let sent = left?.sent ?? [];
  /** Is this entry what was sent? Then it must not count twice. Where nobody can tell it from another meal, it rather does. */
  const isOwn = ({ id, date: on, time, title }) => sent.some((one) => one.date === on && one.time === time && one.title === title && one.others !== null && !one.others.includes(id));
  const sending = ({ date: on, time, title }) => ({
    date: on, time, title: title.replace(/\s+/g, ' '), others: diary.knownDay(on)?.entries.filter((entry) => !isOwn(entry)).map(({ id }) => id) ?? null,
  });

  const drop = async () => {
    await written.stop();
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
    eaten: { moment: when.state, isOwn, signal },
    back: dayAddress(date),
    guard: (ask) => guard(ask && (async () => {
      const leaves = await ask();
      if (leaves) await drop();
      return leaves;
    })),
    save: async (food) => {
      const wanted = { ...when.read(), ...food };
      // The key of the draft goes along, so it is written once also after a reload.
      const before = sent;
      sent = [...before, sending(wanted)];
      await written.now();
      let entry = await api.addEntry({ key: draft.key, ...wanted }).catch((problem) => {
        if (problem instanceof api.ApiError && !problem.passing) sent = before;
        throw problem;
      });
      // An earlier try got there, with what was filled in at that time.
      if (!holds(entry, asStored(wanted))) entry = await rewrite(entry, wanted);
      await drop();
      forgetWritten();
      diary.add(entry);
      notice(`Zapsáno ${onDay(entry.date, now().date)}.`);
      return dayAddress(entry.date);
    },
  });
  const written = keepWritten(screen, () => ({ ...screen.content(), when: when.state(), sent }), async (content) => {
    draft = await keepDraft({ kind: 'hand', content }, draft);
  }, signal);
  // Loading the page again must not put it in once more.
  if (first) history.replaceState(null, '', `#/new-entry/${date}`);
  if (first && !begun) notice(`${named(first.name)} už tu není.`);
  // There is nothing to look at before the first food.
  if (begun) setTimeout(() => { screen.put(begun); written.now(); });
  else if (!left?.items.length) setTimeout(() => screen.choose().then(written.now));
  return screen.element;
}

/** What the server knows about its sum, null when that is not known here. */
const totalsOf = (items) => (items.every((item) => item.fat_high !== undefined)
  ? sumOf(items) : null);

/** A meal that the server did not take as it was. Until it is saved it stays as it is. */
export async function mendEntry({ key, guard, signal }) {
  await Promise.all([prepare(), ready()]);
  const meal = await mealToMend(key);
  if (!meal) throw new api.ApiError('Tohle jídlo už na opravu nečeká.', 404);
  const when = whenChoice(meal.moment);
  return editor({
    heading: 'Upravit jídlo',
    intro: meal.guessed && h('p', { class: 'hint' }, 'Hodnoty jsou za celé jídlo. Kolik gramů to bylo, se už neví, doplň to aspoň odhadem.'),
    food: meal,
    more: when.element,
    eaten: { moment: when.state, isOwn: () => false, signal },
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
    await removeMeal(id);
    guard(null);
    location.replace('#/again');
    notice('Jídlo je smazané.');
  };
  const home = isRecipe(meal) ? `#/meals/${id}/portion` : '#/again';
  return editor({
    heading: isRecipe(meal) ? 'Recept' : 'Moje jídlo',
    food: meal,
    pot: meal,
    back: home,
    guard,
    end: h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat z mých jídel')),
    save: async (food) => {
      const { revision, items } = meal;
      try {
        await saveOver({
          revision,
          sent: asStored(food, items),
          save: () => changeMeal(id, { revision, ...food }),
          load: async () => pick(await readMeals(), id, missing),
        });
      } catch (problem) {
        if (problem instanceof Changed) meal = problem.stored;
        throw problem;
      }
      return food.portions > 1 ? `#/meals/${id}/portion` : '#/again';
    },
  }).element;
}
