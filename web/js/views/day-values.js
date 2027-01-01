// What a day, a sitting and a meal say about energy and the other values, also
// one next to the other. What is left of the fat stands elsewhere; here is what
// was eaten.
// Unknown is never a zero, and of a part only "at least" is said: which of them
// it is says `knownOf`, for all of these.

import { isPartlyKnown } from '../as-left.js';
import { h, icon } from '../dom.js';
import { grams, gramsOf, kcal, kilojoules, number, outOf } from '../format.js';
import { COUNTED, sumOf } from '../nutrients.js';
import { knownOf, nutritionTable, UNKNOWN } from '../nutrition-table.js';
import { mostFat } from '../parts.js';

const isKnown = ({ items }) => items.length > 0;
const isLeast = ({ at_least: partly = [] }, name, isPartly) => isPartly || partly.includes(name);

/** The same as `knownOf`, only "aspoň" is an element of its own, to be smaller or only heard. */
const leastIn = (className, value, write, isLess) => (isLess && knownOf(value, write, true) !== UNKNOWN
  ? [h('span', { class: className }, 'aspoň '), write(value)] : knownOf(value, write, isLess));

/** The values of the day `present`; `waiting` are those of what it only counts in, `uncounted` as from `uncountedWords`. */
function eatenOf({ entries, missing, totals }, waiting, uncounted) {
  const eaten = [...entries.filter(isKnown).map((entry) => entry.totals), ...waiting];
  // What is counted with is the number of the head of the day; it does not have the rest.
  const values = sumOf(eaten);
  for (const name of COUNTED) if (values[name] !== null) values[name] = totals[name];
  return { values, isPartly: missing > 0 || Boolean(uncounted?.isMore), isAny: eaten.length > 0 };
}

/** How much of the goal it is; decorative, the same is said in words. More than a goal is no fault, more than a limit is. */
function bar(value, goal, isLimit = false) {
  const element = h('span', { class: `eaten-bar ${isLimit && value > goal ? 'over' : ''}`, 'aria-hidden': 'true' }, h('i'));
  element.firstChild.style.width = `${Math.min(100, ((value ?? 0) / goal) * 100)}%`;
  return element;
}

const withoutUnit = (text) => text.replace(/\D+$/, '');
/** "17 / 50 g", which is heard as "17 z 50 g"; `seen` is the goal for the eyes. */
const against = (goal, seen = goal) => [' ', h('small', { class: 'eaten-goal' }, h('span', { 'aria-hidden': 'true' }, `/\u00a0${seen}`), h('span', { class: 'visually-hidden' }, outOf(goal)))];

/** "Aspoň" is said once over all the values when the energy is known, else each would be too long to stand next to the others. */
const isSaidOnce = (values, isPartly) => isPartly && knownOf(values.kcal, kcal, true) !== UNKNOWN;
/** One value; who listens hears "aspoň" at each of them. */
const valueOf = (values, name, write, isPartly) => leastIn(isSaidOnce(values, isPartly) ? 'visually-hidden' : 'eaten-least', values[name], write, isLeast(values, name, isPartly));
const isSaid = (values, name, write, isPartly) => knownOf(values[name], write, isLeast(values, name, isPartly)) !== UNKNOWN;

/** The fat of `day` and what it is compared with: with the diet its upper estimate and a {limit}, else the likely one and a {goal}. */
const comparedFat = ({ diet, target }) => (diet ? { name: 'fat_high', limit: diet.limits.day } : { name: 'fat', goal: target?.fat });

/**
 * One value of a day {values, isPartly} against its goal or limit, when it has one, with a bar. The unit is said by
 * the goal; without a value the goal alone would say nothing. `under` is what stands between it and the bar,
 * with `isBare` the unit is only heard, as it stands right next to it.
 */
function measured({ values, isPartly }, name, { goal = null, limit = null, write = grams, under = null, isBare = false } = {}) {
  const most = limit ?? goal;
  const wanted = most && (limit === null ? write(goal) : `${number(limit)}\u00a0g`);
  const isCompared = most && isSaid(values, name, write, isPartly);
  return [
    h('strong', {}, valueOf(values, name, (value) => (isCompared ? withoutUnit(write(value, limit)) : write(value, limit)), isPartly)),
    isCompared && against(wanted, isBare ? withoutUnit(wanted) : wanted),
    under,
    most && bar(values[name], most, limit !== null),
  ];
}

/**
 * The classic overview of what was eaten on the day, against the goal when there
 * is one. A tap anywhere on it unfolds the whole table under it. Returns
 * {element, draw}: the same element stays, so that neither a tap nor the open
 * table is lost when the day is drawn again.
 *
 * `draw` takes the day, `waiting` and `uncounted` as above, `counting`, the words
 * about meals that are just being counted when nothing above says them, and
 * `isLeftSaid`, whether what is left of the energy stands over it. Without that
 * and without the diet the energy here is the number of the day.
 */
export function dayValues() {
  const table = h('div', { id: 'day-table', class: 'day-nutrition', hidden: true });
  const word = h('span', {}, 'Víc');
  const more = h('button', { type: 'button', class: 'eaten-more', 'aria-expanded': 'false', 'aria-controls': 'day-table', 'data-focus': 'day-table', onclick: () => {
    table.hidden = !table.hidden;
    more.setAttribute('aria-expanded', String(!table.hidden));
    word.textContent = table.hidden ? 'Víc' : 'Míň';
  } }, word, h('span', { class: 'visually-hidden' }, ' hodnot dne'), icon('open'));
  const label = h('p', { class: 'left-eaten' });
  const values = h('dl', { class: 'values' });
  const element = h('div', { class: 'eaten' }, h('div', { class: 'eaten-head' }, label, more, values), table);

  const draw = (day, { waiting, uncounted, counting, isLeftSaid }) => {
    const { diet, target } = day;
    const sums = eatenOf(day, waiting, uncounted);
    const { values: eaten, isPartly, isAny } = sums;
    const isEnergyKnown = isSaid(eaten, 'kcal', kcal, isPartly);
    const one = (name, key, goal, kind = '') => h('div', { class: kind }, h('dt', {}, name), h('dd', {}, measured(sums, key, goal)));
    const { name: fat, ...ofFat } = comparedFat(day);

    more.hidden = !isAny;
    label.textContent = [`Snědeno${isSaidOnce(eaten, isPartly) ? ' aspoň' : ''}`, counting].filter(Boolean).join(', ');
    values.replaceChildren(
      h('div', { class: `eaten-main ${diet || isLeftSaid ? '' : 'left'}` },
        h('dt', {}, 'Energie'),
        h('dd', {}, measured(sums, 'kcal', { goal: target?.kcal, write: kcal })),
        isEnergyKnown && h('dd', { class: 'eaten-joules' }, kilojoules(eaten.kcal))),
      one('Bílkoviny', 'protein', { goal: target?.protein }, 'eaten-main'),
      one('Sacharidy', 'carbs', { goal: target?.carbs }),
      one('Cukry', 'sugars'),
      one('Tuky', fat, ofFat),
      one('Vláknina', 'fiber', { goal: target?.fiber }));
    table.replaceChildren(...(isAny ? [
      nutritionTable([{ name: 'Celkem', values: eaten, limit: diet?.limits.day }], { caption: 'Výživové hodnoty dne', isPartly }),
      h('p', { class: 'hint' }, 'Hodnoty jsou odhad.')] : []));
  };
  return { element, draw };
}

/** The fat of a meal in one number, with the diet the upper estimate: "až 19 g". */
function fatOfMeal({ totals }, limits, isPartly) {
  if (!limits) return valueOf(totals, 'fat', grams, isPartly);
  return isPartly ? valueOf(totals, 'fat_high', (value) => grams(value, limits.meal), true) : mostFat(totals, limits.meal);
}

/**
 * What a meal had next to its whole `day` with it: the main values, each of the day against its goal. One that is
 * not on the day any more, as it is just being deleted, stands there alone. Null when nobody knows any value of the
 * meal. With `isPartly` more of it was eaten than its values say, `waiting` and `uncounted` are as for the day
 * itself, `isToday` whether it is the present day.
 */
export function mealInDay(entry, day, { waiting, isPartly, uncounted, isToday }) {
  const { totals } = entry;
  const { diet, target } = day;
  const sums = eatenOf(day, waiting, uncounted);
  const { name: fat, ...ofFat } = comparedFat(day);
  /** The name of a column with the "aspoň" that holds for all of it. */
  const column = (name, values, isLess) => `${name}${isSaidOnce(values, isLess) ? ' aspoň' : ''}`;
  const isOnDay = day.entries.some(({ id }) => id === entry.id);
  const heads = [column('Tohle jídlo', totals, isPartly), isOnDay && column(isToday ? 'Dnes' : 'Ten den', sums.values, sums.isPartly)].filter(Boolean);
  const inGrams = (key) => h('strong', {}, valueOf(totals, key, grams, isPartly));
  const joules = ({ kcal: energy }, isLess) => isSaid({ kcal: energy }, 'kcal', kcal, isLess) && h('small', { class: 'eaten-joules' }, kilojoules(energy));
  const rows = [
    ['kcal', 'Energie', [h('strong', {}, valueOf(totals, 'kcal', kcal, isPartly)), joules(totals, isPartly)],
      measured(sums, 'kcal', { goal: target?.kcal, write: kcal, under: joules(sums.values, sums.isPartly), isBare: true })],
    ['protein', 'Bílkoviny', inGrams('protein'), measured(sums, 'protein', { goal: target?.protein })],
    ['carbs', 'Sacharidy', inGrams('carbs'), measured(sums, 'carbs', { goal: target?.carbs })],
    ['sugars', 'z toho cukry', inGrams('sugars'), measured(sums, 'sugars')],
    [fat, 'Tuky', h('strong', {}, fatOfMeal(entry, diet?.limits, isPartly)), measured(sums, fat, ofFat)],
  ];
  if (!rows.some(([key]) => isSaid(totals, key, grams, isPartly))) return null;
  return h('div', { class: 'in-day' }, h('table', { role: 'table' },
    h('caption', { class: 'visually-hidden' }, isOnDay ? 'Hlavní hodnoty jídla a dne' : 'Hlavní hodnoty jídla'),
    h('thead', { role: 'rowgroup' }, h('tr', { role: 'row' },
      h('th', { scope: 'col', role: 'columnheader' }, h('span', { class: 'visually-hidden' }, 'Hodnota')),
      heads.map((name) => h('th', { scope: 'col', role: 'columnheader' }, name)))),
    h('tbody', { role: 'rowgroup' }, rows.map(([key, name, ...cells]) => h('tr', { role: 'row', class: key === 'sugars' && 'within' },
      h('th', { scope: 'row', role: 'rowheader' }, name), heads.map((head, index) => h('td', { role: 'cell', 'data-column': head }, cells[index])))))));
}

/** The values of a whole meal in one row, for the time when they are just changing; `limits` are null without the diet. */
export function mealInRow(entry, limits, isPartly) {
  const { totals } = entry;
  return h('div', { class: 'whole-meal' },
    h('p', {}, `Celé jídlo${isSaidOnce(totals, isPartly) ? ' aspoň' : ''}`),
    h('dl', { class: 'values' }, [
      ['Energie', valueOf(totals, 'kcal', kcal, isPartly)],
      ['Bílkoviny', valueOf(totals, 'protein', grams, isPartly)],
      ['Cukry', valueOf(totals, 'sugars', grams, isPartly)],
      ['Tuky', fatOfMeal(entry, limits, isPartly)],
    ].map(([name, value]) => h('div', {}, h('dt', {}, name), h('dd', {}, value)))));
}

/**
 * What the `entries` of one sitting had, null when nobody knows any of it. `fat`
 * is the sum of it as the server says it, false without the diet, `limit` the
 * one to compare it with or null. Without `isWhole` something eaten is in no sum.
 */
export function sittingWords(entries, { fat, limit, isWhole }) {
  const known = entries.filter(isKnown);
  if (known.length === 0) return null;
  const isPartly = known.some((entry) => isPartlyKnown(entry));
  const say = (name, value, write, of = '') => {
    const text = knownOf(value, write, isPartly || !isWhole);
    return text === UNKNOWN ? { text: `${name} ${UNKNOWN}` } : { text: `${isPartly ? text : write(value)}${of}`, isKnown: true };
  };
  const said = [
    say('energie', sumOf(known.map(({ totals }) => totals)).kcal, kcal),
    ...(fat === false ? [] : [say('tuk', fat, (value) => (limit === null ? grams(value) : gramsOf(value, limit)), ' tuku')]),
  ];
  // "Aspoň" stands at each value, "zatím" says it of all: more of them is coming.
  return `${!isWhole && !isPartly && said[0].isKnown ? 'zatím ' : ''}${said.map(({ text }) => text).join(', ')}`;
}

/** The large number at the side of a meal is what the day is about: fat, or energy without the diet, when `limits` are null. */
export function mealNumber(entry, limits) {
  const [value, write, name, of] = limits ? [entry.totals.fat_high, (fat) => grams(fat, limits.meal), 'tuk', 'tuku'] : [entry.totals.kcal, kcal, 'energie', null];
  const isLess = isPartlyKnown(entry);
  const said = knownOf(value, write, isLess) === UNKNOWN ? name : of;
  return [h('strong', {}, leastIn('at-least', value, write, isLess)), said && [' ', h('span', {}, said)]];
}

/** The second line of a meal: the values that the number at its side is not. */
export function mealValues(entry, isOnDiet) {
  const say = (name, write) => knownOf(entry.totals[name], write, isLeast(entry.totals, name, isPartlyKnown(entry)));
  const parts = [isOnDiet ? say('kcal', kcal) : `tuky ${say('fat', grams)}`, `bílkoviny ${say('protein', grams)}`, `sacharidy ${say('carbs', grams)}`];
  // "Neví se" alone would not say what.
  if (isOnDiet && parts[0] === UNKNOWN) parts[0] = `energie ${UNKNOWN}`;
  return h('span', { class: 'meal-values' }, parts.map((part, index) => [h('span', {}, `${part.replaceAll(' ', '\u00a0')}${index < parts.length - 1 ? ',' : ''}`), ' ']));
}
