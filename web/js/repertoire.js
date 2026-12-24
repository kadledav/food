// What the person eats again and again: own meals and those of the diary, in
// one list. The last known one is kept in the phone.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { inHundred, kcal } from './format.js';
import { kindAt } from './when.js';

/** {meals, recent, items, foods} as the server gives them. */
let known = null;

export function recall() {
  known = remembered('repertoire');
}

export function forget() {
  known = null;
}

export async function loadRepertoire() {
  const [meals, { meals: recent, items }, foods] = await Promise.all([api.meals(), api.recent(), api.foods()]);
  known = { meals, recent, items, foods };
  remember('repertoire', known);
}

const plain = (text) => text.toLocaleLowerCase('cs').normalize('NFD').replace(/\p{M}/gu, '');
/** Does each word of `text` begin some word of `name`? Accents do not matter. */
export function matches(name, text) {
  const words = plain(name).split(/[^\p{L}\p{N}]+/u);
  return plain(text).split(/\s+/).filter(Boolean).every((part) => words.some((word) => word.startsWith(part)));
}

/**
 * [{source, title, totals, portion, own, photo, times, kinds}]: `source` and `totals`
 * are for a job of the queue, `totals` has the energy and the upper estimate of
 * the fat when it is known, `portion` is what they stand for, `own` is the
 * number of the own meal, `kinds` says how many times it was which kind of meal.
 */
function all() {
  if (!known) return [];
  const past = new Map(known.recent.map((meal) => [plain(meal.title), meal]));
  const own = known.meals.map(({ id, title, totals, kinds }) => {
    const same = past.get(plain(title));
    past.delete(plain(title));
    return {
      source: { meal: id }, title, totals, portion: 1, own: id,
      photo: same?.photo ?? null, times: same?.count ?? 0, kinds: kinds ?? same?.kinds ?? {},
    };
  });
  return [...own, ...[...past.values()].map((meal) => ({
    source: { entry: meal.entry_id }, title: meal.title, totals: { kcal: meal.kcal, fat_high: meal.fat_high }, portion: meal.portion ?? 1, own: null,
    photo: meal.photo ?? null, times: meal.count, kinds: meal.kinds ?? {},
  }))];
}

/** From the most likely one at this time of day. */
export function likely(time) {
  const kind = kindAt(time);
  const now = (meal) => meal.kinds[kind] ?? 0;
  return all().sort((a, b) => now(b) - now(a) || b.times - a.times || (b.own !== null) - (a.own !== null));
}

/** The photo of the last meal with this name, null without one. */
export const photoOf = (title) => known?.recent.find((meal) => plain(meal.title) === plain(title))?.photo ?? null;

export const ownMeal = (id) => known?.meals.find((meal) => meal.id === id) ?? null;
export const ownFoods = () => known?.foods ?? [];
/** Puts in a food that was just saved. */
export function learnFood(food) {
  if (!known) return;
  known = { ...known, foods: [...known.foods.filter(({ id }) => id !== food.id), food].sort((a, b) => a.name.localeCompare(b.name, 'cs')) };
  remember('repertoire', known);
}
/** How much of the product with this barcode it was the last time, in its `unit`; null when nobody knows. */
export const lastAmount = (barcode, unit) => known?.items.find(({ code, unit: its = 'g' }) => code === barcode && its === unit)?.grams ?? null;

/** Single foods to be put into a meal, own ones first, in the shape for `itemsField`. */
export const offers = () => [
  ...ownFoods().map(({ id, name, per_100: values, flags, unit }) => ({
    name, grams: 100, ...values, flags: flags ?? undefined, food_id: id, unit, about: `vlastní potravina, ${kcal(values.kcal)} ${inHundred(unit)}`,
  })),
  ...(known?.items ?? []).filter(({ name }) => !ownFoods().some((food) => plain(food.name) === plain(name))),
];
