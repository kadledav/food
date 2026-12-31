// The values of food as a label has them: in its order, energy in both units,
// and what nobody knows said.

import { h } from './dom.js';
import { finely, grams, kcal, kilojoules } from './format.js';

export const UNKNOWN = 'neví se';
/** Of fewer values than there is food nothing may look as if it were all. */
const atLeast = (text) => (isTiny(text) ? UNKNOWN : `aspoň\u00a0${text}`);
/** "do 0,1 g", "méně než 1 z 15 g": what it is about or at most is said by that already, and as the least it says nothing. */
const isTiny = (text) => /^(?:do|méně než)\s/.test(text);
const about = (word, text) => (isTiny(text) ? text : `${word}\u00a0${text}`);
/** "5,5 až 7,5 g", never broken; a word before it stands above it in a narrow column. */
const range = (likely, most) => `${likely.replace(/\u00a0g$/, '')}\u00a0až\u00a0${most}`;

/** What a label rarely says, so it is always counted: the fat without the saturated one. */
function unsaturated({ fat, fat_high: high, saturated_fat: saturated, at_least: partly = [] }, isPartly) {
  if (high === 0 && !isPartly) return finely(0);
  if (saturated == null || (isPartly && fat <= saturated)) return UNKNOWN;
  // As much as the fat over it is unsure, so that the rows add up.
  const [likely, most] = [fat, high].map((value) => finely(Math.max(0, value - saturated)));
  // Some of what is not said may be the saturated one.
  if (partly.includes('saturated_fat')) return isPartly ? UNKNOWN : about('nejvýš', most);
  const isRange = high > fat && most !== likely;
  if (isPartly) return isRange ? `aspoň ${range(likely, most)}` : atLeast(likely);
  if (!isRange) return about('asi', likely);
  return fat <= saturated || isTiny(likely) ? about('do', most) : `asi ${range(likely, most)}`;
}

/** As the limit is told elsewhere: whole grams that stay on its side. */
const ofFat = (value, limit) => (value < 10 ? finely(value) : grams(value, limit));
function wholeFat({ fat, fat_high: high }, isPartly, limit) {
  const [likely, most] = [ofFat(fat, limit), ofFat(high, limit)];
  if (high <= fat || most === likely) return isPartly ? (high > 0 ? atLeast(likely) : UNKNOWN) : likely;
  // The same range as at the food over it, only finer. Its upper end is what the head of the day counts with.
  const isFromNothing = fat === 0 || isTiny(likely);
  if (isPartly) return isTiny(most) ? UNKNOWN : `aspoň ${range(isFromNothing ? '0' : likely, most)}`;
  return isFromNothing ? `do\u00a0${most}` : range(likely, most);
}

/** One value as `write` says it; with `isLeast` something in it is not known, so it is "at least" that, and a zero says nothing. */
export function knownOf(value, write, isLeast) {
  if (value == null || (value === 0 && isLeast)) return UNKNOWN;
  return isLeast ? atLeast(write(value)) : write(value);
}

const plain = (name, digits) => ({ [name]: value, at_least: partly = [] }, isPartly) => knownOf(value, (known) => finely(known, digits), isPartly || partly.includes(name));

function wholeEnergy({ kcal: energy }, isPartly) {
  if (energy === 0 && isPartly) return UNKNOWN;
  const joules = kilojoules(energy);
  return [h('span', {}, `${isPartly ? atLeast(joules) : joules}\u00a0/`), ' ', h('span', {}, kcal(energy))];
}

/** [key, name, whether it is a part of the one before, what stands in its cell] */
const ROWS = [
  ['kcal', 'Energie', false, wholeEnergy],
  ['fat', 'Tuky', false, wholeFat],
  ['saturated_fat', 'z toho nasycené', true, plain('saturated_fat')],
  ['unsaturated_fat', 'z toho nenasycené', true, unsaturated],
  ['carbs', 'Sacharidy', false, plain('carbs')],
  ['sugars', 'z toho cukry', true, plain('sugars')],
  ['fiber', 'Vláknina', false, plain('fiber')],
  ['protein', 'Bílkoviny', false, plain('protein')],
  ['salt', 'Sůl', false, plain('salt', 2)],
];

/**
 * `columns` are [{name, values, limit}], the values as `sumOf` gives them and
 * `limit` the one that the fat is compared with. With `isPartly` there is food
 * that is in no sum. A column may have words instead of values, `said` by the
 * keys of the rows, such as goals. `only` are the keys of the rows to show.
 */
export const nutritionTable = (columns, { caption = null, isPartly = false, only = null } = {}) => h('table', { class: 'nutrition', role: 'table' },
  caption && h('caption', {}, caption),
  h('thead', { role: 'rowgroup' }, h('tr', { role: 'row' }, h('th', { scope: 'col', role: 'columnheader' }, h('span', { class: 'visually-hidden' }, 'Hodnota')),
    columns.map(({ name }) => h('th', { scope: 'col', role: 'columnheader' }, name)))),
  h('tbody', { role: 'rowgroup' }, ROWS.filter(([key]) => !only || only.includes(key)).map(([key, name, isPart, write]) => h('tr', { role: 'row', class: isPart && 'within' },
    h('th', { scope: 'row', role: 'rowheader' }, name),
    columns.map(({ name: column, values, limit, said }) => h('td', { role: 'cell', 'data-column': column }, said ? said[key] : write(values, isPartly, limit)))))));
