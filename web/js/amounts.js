// Another weight of one food in a meal: its values follow it in proportion. A
// change says how much of the food was eaten, as the person has seen it.

import { remember, remembered } from './device.js';
import { isAsRich } from './nutrients.js';
import { portionOf, scaled } from './portion.js';

/** The server takes no more of one food. */
const MOST_GRAMS = 5000;

const tenths = (value) => Math.floor(value * 10 + 1e-6) / 10;
/** So much of one food may have been eaten: the whole of a part has to be possible too. */
export const mostGrams = ({ portion }) => tenths(MOST_GRAMS * Math.min(1, portion));

/** Two weights, when the server rounds to tenths. */
export const isSoMuch = (one, other) => Math.abs(one - other) < 0.06;

/** Is it the same food, maybe another amount of it? Two may have the same name, and one name may get other values. */
export const isSameFood = (one, other) => ['name', 'unit', 'source', 'code'].every((name) => (one[name] ?? null) === (other[name] ?? null)) && isAsRich(one, other);

/** Is it the weight {grams, portion}, or the same one of the whole when another part of it was chosen since? */
const weighs = (grams, portion, one) => isSoMuch(grams, one.grams)
  || Math.abs(grams - one.grams * portion / one.portion) < 0.06 * Math.max(1, portion / one.portion);

/** Does the entry have still what a change {position, food, from} was about: that food, with one of the weights `from`? */
export function isAbout({ position, food, from }, { portion, items }) {
  const item = items[position];
  return item !== undefined && isSameFood(food, item) && from.some((one) => weighs(item.grams, portion, one));
}

// The phone that changed a weight remembers the food as it was before the first
// change, so that the way back gives exactly that, and so do more changes one
// after another.
const MOST_REMEMBERED = 60;
const all = () => remembered('amounts') ?? [];
const isAt = ({ id }, position) => (one) => one.id === id && one.position === position;

/** Is there the same food once more? Then nobody can tell which one stays when one of them is deleted. */
const isTwin = ({ items }, position) => items.some((one, index) => index !== position && isSameFood(one, items[position]));

/**
 * Where the food that stood at `position` of the meal `before` is in the meal `now`, null when it is not there or nobody
 * can tell. Its weight, its values and the added fat may be other ones, and it may be called as it was offered.
 */
export function placeOf(before, position, now) {
  const names = ({ items }) => items.filter(({ added }) => !added).map(({ name }) => name);
  const called = (index) => [before.items[index].name, before.proposals?.find((one) => one.position === index)?.item.name];
  const [then, present] = [names(before), names(now)];
  if (then.length === present.length && present.every((name, index) => called(index).includes(name))) return position;
  const places = ({ items }) => items.flatMap(({ name }, index) => (called(position).includes(name) ? [index] : []));
  return places(before).length === 1 && places(now).length === 1 ? places(now)[0] : null;
}

/**
 * {item, seen, weights}: the whole portion of the food before the first change of its weight, what was eaten of it,
 * and that weight with all that this phone has made of it, [{grams, portion}]. Undefined when this phone knows none,
 * or when somebody else has weighed it since.
 */
const knownAt = (entry, position) => (entry.before_correction || isTwin(entry, position) ? undefined // After a correction the model has said how much it is.
  : all().find((one) => isAt(entry, position)(one) && isAbout({ position, food: one.seen, from: one.weights }, entry)));

/** The whole portion of the food as it was before the first change of its weight, as it is now when this phone knows of none. */
export const formerItem = (entry, position) => (knownAt(entry, position) ?? { item: portionOf(entry).items[position] }).item;

/** To be said before a change to so many `grams`. */
export function rememberFormer(entry, position, grams) {
  const others = all().filter((one) => !isAt(entry, position)(one));
  const { portion, items: { [position]: seen } } = entry;
  const { weights, ...former } = knownAt(entry, position) ?? { item: formerItem(entry, position), seen, weights: [{ grams: seen.grams, portion }] };
  const known = { id: entry.id, position, ...former, weights: [...weights, { grams, portion }] };
  remember('amounts', [...(isTwin(entry, position) ? [] : [known]), ...others].slice(0, MOST_REMEMBERED));
}

/** The items of the whole portion when `grams` were eaten of the one at `position`. */
export function reweighed(entry, position, grams) {
  const former = formerItem(entry, position);
  const whole = grams / entry.portion;
  return portionOf(entry).items.map((item, index) => (index === position ? { ...scaled([former], whole / former.grams)[0], grams: whole } : item));
}
