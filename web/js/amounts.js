// Another weight of one food in a meal: its values follow it in proportion. All
// weights here are of the whole portion of the entry, whatever part was eaten.

import { remember, remembered } from './device.js';
import { portionOf, scaled } from './portion.js';
import { holds } from './saved.js';

/** The server takes no more of one food. */
export const MOST_GRAMS = 5000;

/** The food at `position` in the whole portion. */
export const wholeItem = (entry, position) => portionOf(entry).items[position];

/** Two weights in the whole portion of an entry: what was eaten of it the server rounds to tenths. */
export const isSoMuch = ({ portion }, one, other) => Math.abs(one - other) * portion < 0.06;

// The phone that changed a weight remembers the food as it was before the first
// change, so that the way back gives exactly that, and so do more changes one
// after another.
const MOST_REMEMBERED = 60;
const all = () => remembered('amounts') ?? [];
const isAt = ({ id }, position) => (one) => one.id === id && one.position === position;

/** Is `item` still only another amount of `first`? What comes from a package the server counts by itself. */
const isSameFood = (first, item) => ['name', 'unit', 'source', 'code'].every((name) => (first[name] ?? null) === (item[name] ?? null))
  && (item.source != null || holds(item, scaled([first], item.grams / first.grams)[0]));

/** The food as it was before the first change of its weight, itself when there was none that this phone knows. */
export function formerItem(entry, position) {
  const item = wholeItem(entry, position);
  // After a correction or a new estimate the model has said how much it is.
  const known = entry.before_correction ? undefined : all().find(isAt(entry, position));
  return known && isSameFood(known.item, item) ? known.item : item;
}

/** To be said before a change. */
export function rememberFormer(entry, position) {
  const others = all().filter((one) => !isAt(entry, position)(one));
  remember('amounts', [{ id: entry.id, position, item: formerItem(entry, position) }, ...others].slice(0, MOST_REMEMBERED));
}

/** The items of the whole portion when the one at `position` weighs `grams`. */
export function reweighed(entry, position, grams) {
  const former = formerItem(entry, position);
  return portionOf(entry).items.map((item, index) => (index === position ? { ...scaled([former], grams / former.grams)[0], grams } : item));
}
