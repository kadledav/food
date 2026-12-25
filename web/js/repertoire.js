// What the person eats again and again: own meals and those of the diary, in
// one list. All of the last year is only for who looks for something by name.
// The last known ones are kept in the phone.

import * as api from './api.js';
import { basicFood, basicOffers } from './basic-foods.js';
import { remember, remembered } from './device.js';
import { inHundred, kcal, now } from './format.js';
import { COUNTED, DETAILS, nutrientsOf } from './nutrients.js';
import { amountWords } from './parts.js';
import { ofPortion, scaled } from './portion.js';
import { orGone } from './saved.js';
import { kindAt } from './when.js';
import { matches, plain } from './words.js';

/** {meals, recent, items, foods} as the server gives them, `asOf` which day. */
let known = null;
/** {revision, whole, meals, items} of the whole year, `asOf` which day the server confirmed it, null when it was never needed. */
let year = null;

/**
 * Keeps the order of answers that may overtake each other: over a weak signal an old one can come
 * long after a newer one, and would take away what is already in the list. `ask` is called with
 * the question and returns what to ask with the answer: is it still news? After `outdate` nothing
 * that is on the way is, and `isAnswered` says whether anything newer has come since.
 */
function inOrder() {
  let asked = 0;
  let oldest = 0;
  let answered = false;
  return {
    ask: () => {
      asked += 1;
      const turn = asked;
      return () => {
        if (turn < oldest) return false;
        oldest = turn;
        answered = true;
        return true;
      };
    },
    outdate: () => {
      oldest = asked + 1;
      answered = false;
    },
    isAnswered: () => answered,
  };
}
const lists = inOrder();
const years = inOrder();

export function recall() {
  year = remembered('eaten');
  known = remembered('repertoire');
  // Of an older version, without portions.
  if (known?.meals.some(({ per_portion: whole }) => whole === undefined)) known = null;
}

export function forget() {
  known = null;
  year = null;
  lists.outdate();
  years.outdate();
}

export async function loadRepertoire() {
  const isNews = lists.ask();
  const [meals, { meals: recent, items }, foods] = await Promise.all([api.meals(), api.recent(), api.foods()]);
  if (!isNews()) {
    // From before something was saved here: it is asked for again, else the list would wait for the next time.
    if (!lists.isAnswered()) await loadRepertoire();
    return;
  }
  known = { meals, recent, items, foods, asOf: now().date };
  remember('repertoire', known);
}

/** Makes sure that the year is as the server has it now; only another one is sent. */
export async function loadYear() {
  const isNews = years.ask();
  const before = year;
  const fresh = await api.eaten(before?.revision);
  if (!isNews()) return;
  const asOf = now().date;
  if (!fresh && year === before && year.asOf === asOf) return;
  year = { ...(fresh ?? before), asOf };
  remember('eaten', year);
}

/** Is there everything of the last year, not only what was eaten most often? */
export const isWholeYear = () => year?.whole !== false;

/** A meal of the diary in the shape of `all`, `copy` is what it is known from. */
const ofDiary = (meal, copy) => ({
  asOf: copy.asOf, ofYear: copy === year,
  source: { entry: meal.entry_id }, title: meal.title, totals: { kcal: meal.kcal, fat: meal.fat, fat_high: meal.fat_high }, portion: meal.portion ?? 1, own: null, left: 0, helping: null, unknown: meal.incomplete,
  photo: meal.photo ?? null, times: meal.count, kinds: meal.kinds ?? {}, usual: meal.usual_at ?? [],
});

/**
 * [{source, title, totals, portion, own, helping, unknown, photo, times, kinds}]: `source` and
 * `totals` are for a job of the queue, `totals` has the energy and the upper estimate of
 * the fat when it is known, `portion` is what they stand for, `own` is the
 * number of the own meal, `left` how many portions of its pot are most likely left (0 without a begun one), `helping` what `writeAgain` needs for a part of a
 * recipe, null for others, `kinds` says how many times it was which kind of meal,
 * `usual` at which kinds it is offered by itself. With `unknown`
 * something in it is in no sum. `asOf` is the day when the phone got it, `ofYear` says that it is only in the year.
 */
function all() {
  if (!known) return [];
  const past = new Map(known.recent.map((meal) => [plain(meal.title), meal]));
  const own = known.meals.map((meal) => {
    const { id, title, unknown, per_portion: whole, kinds } = meal;
    const same = past.get(plain(title));
    past.delete(plain(title));
    // Of a pot as much as the last time, of a meal all of it.
    const portion = isRecipe(meal) ? lastPortion(meal) : 1;
    return {
      asOf: known.asOf, ofYear: false,
      source: { meal: id }, title, totals: ofPortion(whole, portion), portion, own: id, unknown: unknown.length > 0,
      helping: isRecipe(meal) ? helpingOf(meal, portion) : null,
      left: meal.pot_left ?? 0,
      photo: same?.photo ?? null, times: same?.count ?? 0, kinds: kinds ?? same?.kinds ?? {}, usual: meal.usual_at ?? [],
    };
  });
  return [...own, ...[...past.values()].map((meal) => ofDiary(meal, known))];
}

/** The first one of each `key`. */
function once(list, key) {
  const seen = new Set();
  return list.filter((one) => !seen.has(key(one)) && seen.add(key(one)));
}

/** Is it a pot for more portions, not one plate? */
export const isRecipe = ({ portions }) => portions > 1;

/** What one portion of a pot weighs, null when nobody has weighed it. */
export const portionGrams = ({ cooked_grams: cooked, portions }) => (cooked === null ? null : cooked / portions);

/** For `writeAgain`: `portion` portions of an own meal as it is known here, whatever becomes of it until that gets to the server. */
export function helpingOf(meal, portion) {
  const { id, revision, title, flags, items, unknown, portions, per_portion: totals } = meal;
  return {
    source: { meal: id, revision }, title, totals, unknown: unknown.length > 0, factor: portion, weighs: portionGrams(meal),
    food: { title, flags, unknown, items: scaled(items, 1 / portions) },
  };
}

/** From the most likely one at this time of day. */
export function likely(time) {
  const kind = kindAt(time);
  const now = (meal) => meal.kinds[kind] ?? 0;
  return all().sort((a, b) => now(b) - now(a) || b.times - a.times || (b.own !== null) - (a.own !== null));
}

/** Those with such a name, from the most likely one: also what is not in the list any more, from the whole year. */
export function named(text, time) {
  const list = [...likely(time), ...(year?.meals ?? []).map((meal) => ofDiary(meal, year))].filter(({ title }) => matches(title, text));
  return once(list, ({ title }) => plain(title));
}

/** What a cooked pot is for, also when it was not eaten then yet. */
const POT_KINDS = ['lunch', 'dinner'];
/**
 * The first `count` of them. A pot that is begun is among them too, instead of
 * the last one that is not offered at this time by itself.
 */
export function quick(time, count) {
  const kind = kindAt(time);
  const list = likely(time);
  const first = list.slice(0, count);
  const pot = list.find(({ left, kinds }) => left > 0 && (POT_KINDS.includes(kind) || kinds[kind] > 0));
  if (!pot || first.includes(pot)) return first;
  const given = first.length < count ? -1 : first.findLastIndex(({ usual }) => !usual.includes(kind));
  return [...first.filter((_, index) => index !== given), pot];
}

/** How many portions of an own meal it was the last time, 1 when nobody knows. */
export const lastPortion = ({ title }) => known?.recent.find((meal) => plain(meal.title) === plain(title))?.portion ?? 1;

/** The photo of the last meal with this name, null without one. */
export const photoOf = (title) => known?.recent.find((meal) => plain(meal.title) === plain(title))?.photo ?? null;

export const ownMeal = (id) => known?.meals.find((meal) => meal.id === id) ?? null;

/** Puts in an own meal as the server has just told it; what was asked for before that does not know it. */
function learnMeal(meal) {
  // An answer about it may be late too, and what is known already is no news.
  if (ownMeal(meal.id)?.revision >= meal.revision) return;
  lists.outdate();
  if (!known) return;
  // How often it is eaten when is only in the list of all.
  known = { ...known, meals: [...known.meals.filter(({ id }) => id !== meal.id), { ...ownMeal(meal.id), ...meal }].sort((a, b) => a.title.localeCompare(b.title, 'cs')) };
  remember('repertoire', known);
}
export const ownFoods = () => known?.foods ?? [];
/** The same for a food. */
function learnFood(food) {
  if (ownFoods().find(({ id }) => id === food.id)?.revision >= food.revision) return;
  lists.outdate();
  if (!known) return;
  known = { ...known, foods: [...known.foods.filter(({ id }) => id !== food.id), food].sort((a, b) => a.name.localeCompare(b.name, 'cs')) };
  remember('repertoire', known);
}
/** Takes out of `list`, 'meals' or 'foods', what was deleted. */
function leaveOut(list, id) {
  lists.outdate();
  if (!known) return;
  known = { ...known, [list]: known[list].filter((one) => one.id !== id) };
  remember('repertoire', known);
}

/**
 * Own meals and foods are read, saved and deleted only through these, never by the calls themselves: so the phone
 * never offers one as it was before what the server has told it, whichever screen or job of the queue has asked.
 */
const telling = (ask, learn) => async (...request) => {
  const answer = await ask(...request);
  for (const one of [answer].flat()) learn(one);
  return answer;
};
export const readMeals = telling(api.meals, learnMeal);
export const saveMeal = telling(api.saveMeal, learnMeal);
export const changeMeal = telling(api.changeMeal, learnMeal);
export const mealPart = telling(api.mealPart, ({ meal }) => learnMeal(meal));
export const readFoods = telling(api.foods, learnFood);
export const addFood = telling(api.addFood, learnFood);
export const changeFood = telling(api.changeFood, learnFood);
/** What is gone already is deleted too. */
export async function removeMeal(id) {
  await api.removeMeal(id).catch(orGone);
  leaveOut('meals', id);
}
export async function removeFood(id) {
  await api.removeFood(id).catch(orGone);
  leaveOut('foods', id);
}

/** How much of the product with this barcode it was the last time, in its `unit`; null when nobody knows. */
export const lastAmount = (barcode, unit) => known?.items.find(({ code, unit: its = 'g' }) => code === barcode && its === unit)?.grams ?? null;

/** An item of the diary as it is offered, `copy` is what it is known from. */
const eatenOffer = (item, copy) => ({ ...item, from: 'eaten', asOf: copy.asOf, ofYear: copy === year, about: amountWords(item) });

/**
 * The person's single foods, own ones first, then these `eaten` ones. Two whose names differ only in
 * case or accents are both there: nobody knows which one is meant.
 */
const ownOffers = (eaten) => [
  ...ownFoods().map(({ id, name, per_100: values, flags, unit }) => ({
    from: 'own', name, grams: 100, ...values, flags: flags ?? undefined, food_id: id, unit, about: `vlastní potravina, ${kcal(values.kcal)} ${inHundred(unit)}`,
  })),
  ...once(eaten, ({ name }) => name).filter(({ name }) => !ownFoods().some((food) => plain(food.name) === plain(name))),
];

const eatenLately = () => (known?.items ?? []).map((item) => eatenOffer(item, known));
const eatenInYear = () => [...eatenLately(), ...(year?.items ?? []).map((item) => eatenOffer(item, year))];

/** So many own ones at most, so that the others are not too far. */
const MOST_OWN = 30;

/**
 * Single foods to be put into a meal for the typed text, in the shape for
 * `itemsField`: first those of the person, then the basic ones; `from` says which
 * ones, 'own', 'eaten' or 'basic'. Of two with the same name the person's own food stays; a basic one that was only eaten is no other food.
 * With `ofYear` also what was eaten long ago.
 */
export function offers(text, { ofYear = false } = {}) {
  const basic = basicOffers(text);
  const sameAs = ({ name }) => (one) => plain(one.name) === plain(name);
  const own = ownOffers(ofYear ? eatenInYear() : eatenLately()).filter((food) => matches(food.name, text) || basic.some(sameAs(food))).slice(0, MOST_OWN);
  const instead = own.filter((food) => food.from === 'own' || basicFood(food));
  return [...own, ...basic.filter((food) => !instead.some(sameAs(food)))];
}

/** Is it only that this one thing is not known, whatever the reason? */
const isUnanswered = (problem) => problem instanceof api.ApiError && !(problem instanceof api.LoginNeeded);

/**
 * The one of them that was chosen on another screen, undefined when it is not here any more. `prepared`
 * is a promise of the short lists. What was eaten is asked for by itself, because the phone may
 * have it from before a correction; only without an answer it is that copy, and then `old` says so: what `checkOld` takes, as in `itemsField`.
 */
export async function offered(from, name, prepared) {
  if (from !== 'eaten') {
    await prepared;
    return [...ownOffers([]), ...basicOffers(name)].find((food) => food.from === from && food.name === name);
  }
  const old = eatenInYear().find((food) => food.name === name);
  try {
    const { item } = await api.eatenItem(name);
    return item ? eatenOffer(item, { asOf: now().date }) : undefined;
  } catch (problem) {
    // Without a copy nobody knows whether it is there.
    if (!isUnanswered(problem) || !old) throw problem;
    return { ...old, old };
  }
}

const WORTH = [...COUNTED, ...DETAILS];
/** Both are rounded, so what was counted for another amount is never quite the same. NaN and null: nobody knows. */
const isNear = (one, other, share) => (share === 1 || !Number.isFinite(one) || !Number.isFinite(other) ? one === other || !(Number.isFinite(one) || Number.isFinite(other))
  : Math.abs(one - other * share) <= 0.1 * Math.max(1, share) + 0.01 * Math.abs(one));

/**
 * What the diary has now under the name of this `old` food: {now, isOther, differs, hasOtherFlags}, `now` null
 * when it is not there any more. `here` is what it is like in the form, with the `flags` of all of it. What the
 * person has written there, `old.typed`, is theirs and nothing `isOther` than that; `differs` are the names of values.
 * A flag is a warning, so it counts whatever was written, unless `flags` are among it.
 */
export async function checkOld(old, here) {
  const { item } = await api.eatenItem(old.name);
  const typed = new Set(old.typed);
  if (!item) return { now: null, isOther: WORTH.some((key) => !typed.has(key)), differs: [], hasOtherFlags: false };
  const known = nutrientsOf(item);
  const share = here.grams / item.grams;
  const differs = WORTH.filter((key) => !typed.has(key) && !isNear(here[key], known[key], share));
  const isOther = differs.length > 0 || (!typed.has('unit') && (item.unit ?? 'g') !== (old.unit ?? 'g')) || (!typed.has('grams') && share !== 1);
  const [before, after, inForm] = [old.flags, item.flags, here.flags].map((flags) => flags ?? []);
  const hasOtherFlags = !typed.has('flags')
    && (after.some((flag) => !inForm.includes(flag)) || before.some((flag) => inForm.includes(flag) && !after.includes(flag)));
  return { now: eatenOffer(item, { asOf: now().date }), isOther, differs, hasOtherFlags };
}
