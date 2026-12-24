// Which part of the estimated portion was eaten.

import { remember, remembered } from './device.js';
import { grams, number, plural } from './format.js';

const PORTIONS = [[0.5, '½'], [1, '1'], [1.5, '1½'], [2, '2']];
/** Offered only when just that much fits. Rounded down, so that it does fit. */
const PARTS = [[0.25, '¼'], [0.33, '⅓'], [0.66, '⅔'], [0.75, '¾']];
const NAMES = { 0.25: 'čtvrtka porce', 0.33: 'třetina porce', 0.5: 'půlka porce', 0.66: 'dvě třetiny porce', 0.75: 'tři čtvrtiny porce', 1: 'celá porce', 1.5: 'porce a\u00a0půl', 2: 'dvě porce' };

/** The server takes no more of them at once. */
export const MOST_PORTIONS = 20;

/** Two numbers for one portion: the server rounds thirds in its way. */
export const isSame = (one, other) => Math.abs(one - other) < 0.02;
export const portionName = (factor) => NAMES[Object.keys(NAMES).find((size) => isSame(size, factor))]
  ?? (Number.isInteger(factor) ? plural(factor, 'porce', 'porce', 'porcí') : `${number(factor)}\u00a0porce`);

/** Closer than `isSame`, as with a known weight nothing is rounded: only thirds are. */
const isJust = (size, factor) => Math.abs(size - factor) < 0.005;
/**
 * How much of a pot whose portion `weighs` so many grams, null when nobody
 * knows: by weight, unless it is a usual part. With `both` always by weight too.
 */
export function helpingName(factor, weighs, both = false) {
  if (weighs == null) return portionName(factor);
  const weight = grams(factor * weighs);
  if (!Number.isInteger(factor) && !Object.keys(NAMES).some((size) => isJust(size, factor))) return weight;
  return both ? `${portionName(factor)}, ${weight}` : portionName(factor);
}

/**
 * [{size, label, name}] to choose from: the usual ones and what else
 * is worth offering, the part that fits or the one that is chosen already.
 */
export function portionChoices(...others) {
  const more = PARTS.filter(([size]) => others.some((other) => other != null && isSame(size, other)));
  return [...more, ...PORTIONS].sort(([a], [b]) => a - b).map(([size, label]) => ({ size, label, name: portionName(size) }));
}

/** Values of `portion` portions, when `totals` are those of one. */
export const ofPortion = (totals, portion) => scaled([totals], portion)[0];

/** Items of `factor` times the portion; the server rounds them. */
export const scaled = (items, factor) => items.map((item) => Object.fromEntries(
  Object.entries(item).map(([name, value]) => [name, typeof value === 'number' ? value * factor : value])));

// The server knows the portion, but only its rounded items. The phone that
// chose it remembers the whole one, so choosing 1 after ½ gives back exactly
// the first values.
const MOST_REMEMBERED = 60;
const all = () => remembered('portions') ?? [];

/** {factor, items}: the chosen part and the items of the whole portion. */
export function portionOf({ id, revision, portion, items }) {
  if (portion === 1) return { factor: 1, items };
  const known = all().find((one) => one.id === id && one.revision === revision);
  return { factor: portion, items: known?.items ?? scaled(items, 1 / portion) };
}

/** Say it after each change that keeps the food: `entry` is the new state. */
export function rememberPortion({ id, revision, portion }, { items }) {
  const others = all().filter((one) => one.id !== id);
  const known = portion === 1 ? [] : [{ id, revision, items }];
  remember('portions', [...known, ...others].slice(0, MOST_REMEMBERED));
}
