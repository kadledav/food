// Which part of the estimated portion was eaten.

import { remember, remembered } from './device.js';

export const PORTIONS = [[0.5, '½'], [1, '1'], [1.5, '1½'], [2, '2']];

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
