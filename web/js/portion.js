// Which part of the estimated portion was eaten. The server stores only the
// result, so the phone remembers what it was made from: choosing 1 after ½
// gives back the first values, also after a restart.

import { remember, remembered } from './device.js';

export const PORTIONS = [[0.5, '½'], [1, '1'], [1.5, '1½'], [2, '2']];
const MOST_REMEMBERED = 60;

const all = () => remembered('portions') ?? [];

/** {factor, items}: the chosen part and the items of the whole portion. */
export function portionOf(entry) {
  const known = all().find(({ id, revision }) => id === entry.id && revision === entry.revision);
  return known ?? { factor: 1, items: entry.items };
}

/** Say it after each change that keeps the food: `entry` is the new state. */
export function rememberPortion(entry, { factor, items }) {
  const others = all().filter(({ id }) => id !== entry.id);
  const known = factor === 1 ? [] : [{ id: entry.id, revision: entry.revision, factor, items }];
  remember('portions', [...known, ...others].slice(0, MOST_REMEMBERED));
}

/** Items of `factor` times the portion; the server rounds them. */
export const scaled = (items, factor) => items.map((item) => Object.fromEntries(
  Object.entries(item).map(([name, value]) => [name, typeof value === 'number' ? value * factor : value])));
