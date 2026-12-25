// The values of food as a label has them: in its order, energy in both units,
// and what nobody knows said.

import { h } from './dom.js';
import { finely, grams, kcal, kilojoules } from './format.js';

const UNKNOWN = 'neví se';
/** Of fewer values than there is food nothing may look as if it were all. */
const atLeast = (text) => (isTiny(text) ? UNKNOWN : `aspoň\u00a0${text}`);
/** "do 0,1 g": what it is about or at most is said by that already, and as the least it says nothing. */
const isTiny = (text) => text.startsWith('do');
const about = (word, text) => (isTiny(text) ? text : `${word}\u00a0${text}`);

/** What a label rarely says, so it is always counted: the fat without the saturated one. */
function unsaturated({ fat, saturated_fat: saturated, at_least: partly = [] }, isPartly) {
  if (fat === 0 && !isPartly) return finely(0);
  if (saturated == null || (isPartly && fat <= saturated)) return UNKNOWN;
  const rest = finely(Math.max(0, fat - saturated));
  if (!partly.includes('saturated_fat')) return isPartly ? atLeast(rest) : about('asi', rest);
  // Some of what is not said may be the saturated one.
  return isPartly ? UNKNOWN : about('nejvýš', rest);
}

/** As the limit is told elsewhere: whole grams that stay on its side. */
const ofFat = (value, limit) => (value < 10 ? finely(value) : grams(value, limit));
function wholeFat({ fat, fat_high: high }, isPartly, limit) {
  const [likely, most] = [ofFat(fat, limit), ofFat(high, limit)];
  if (high <= fat || most === likely) return isPartly ? (high > 0 ? atLeast(likely) : UNKNOWN) : likely;
  // The same range as at the food over it, only finer. Its upper end is what the head of the day counts with.
  const isFromNothing = fat === 0 || isTiny(likely);
  if (isPartly) return isTiny(most) ? UNKNOWN : `aspoň\u00a0${isFromNothing ? 0 : likely.replace(/\u00a0g$/, '')} až ${most}`;
  return isFromNothing ? `do\u00a0${most}` : `${likely.replace(/\u00a0g$/, '')} až ${most}`;
}

const plain = (name, digits) => ({ [name]: value, at_least: partly = [] }, isPartly) => {
  if (value == null || (value === 0 && isPartly)) return UNKNOWN;
  const text = finely(value, digits);
  return isPartly || partly.includes(name) ? atLeast(text) : text;
};

function wholeEnergy({ kcal: energy }, isPartly) {
  if (energy === 0 && isPartly) return UNKNOWN;
  const joules = kilojoules(energy);
  return [h('span', {}, `${isPartly ? atLeast(joules) : joules}\u00a0/`), ' ', h('span', {}, kcal(energy))];
}

/** [name, whether it is a part of the one before, what stands in its cell] */
const ROWS = [
  ['Energie', false, wholeEnergy],
  ['Tuky', false, wholeFat],
  ['z toho nasycené', true, plain('saturated_fat')],
  ['z toho nenasycené', true, unsaturated],
  ['Sacharidy', false, plain('carbs')],
  ['z toho cukry', true, plain('sugars')],
  ['Vláknina', false, plain('fiber')],
  ['Bílkoviny', false, plain('protein')],
  ['Sůl', false, plain('salt', 2)],
];

/**
 * `columns` are [{name, values, limit}], the values as `sumOf` gives them and
 * `limit` the one that the fat is compared with. With `isPartly` there is food
 * that is in no sum.
 */
export const nutritionTable = (columns, { caption = null, isPartly = false } = {}) => h('table', { class: 'nutrition', role: 'table' },
  caption && h('caption', {}, caption),
  h('thead', { role: 'rowgroup' }, h('tr', { role: 'row' }, h('th', { scope: 'col', role: 'columnheader' }, h('span', { class: 'visually-hidden' }, 'Hodnota')),
    columns.map(({ name }) => h('th', { scope: 'col', role: 'columnheader' }, name)))),
  h('tbody', { role: 'rowgroup' }, ROWS.map(([name, isPart, said]) => h('tr', { role: 'row', class: isPart && 'within' },
    h('th', { scope: 'row', role: 'rowheader' }, name),
    columns.map(({ name: column, values, limit }) => h('td', { role: 'cell', 'data-column': column }, said(values, isPartly, limit)))))));
