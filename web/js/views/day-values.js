// What a day, a sitting and a meal say about energy and the other values. What
// is left of the fat stands elsewhere, first and larger; here is what was eaten.
// Unknown is never a zero, and of a part only "at least" is said: which of them
// it is says `knownOf`, for all of these.

import { lacksMore } from '../as-left.js';
import { h, icon } from '../dom.js';
import { energyLine } from '../energy.js';
import { grams, gramsOf, kcal, kilojoules, number, outOf } from '../format.js';
import { COUNTED, sumOf } from '../nutrients.js';
import { knownOf, nutritionTable, UNKNOWN } from '../nutrition-table.js';

const isKnown = ({ items }) => items.length > 0;
/** Is something that was eaten with it in no value of it? */
const isPartlyKnown = (entry) => entry.unknown?.length > 0 || lacksMore(entry);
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
/** "17 / 50 g", which is heard as "17 z 50 g". */
const against = (goal) => [' ', h('small', { class: 'eaten-goal' }, h('span', { 'aria-hidden': 'true' }, `/\u00a0${goal}`), h('span', { class: 'visually-hidden' }, outOf(goal)))];

/**
 * The classic overview of what was eaten on the day, against the goal when there
 * is one. A tap anywhere on it unfolds the whole table under it. Returns
 * {element, draw}: the same element stays, so that neither a tap nor the open
 * table is lost when the day is drawn again.
 *
 * `draw` takes the day, `waiting` and `uncounted` as above, `counting`, the words
 * about meals that are just being counted when nothing above says them, `energy`,
 * what is watched, and `when`, both as for `energyLine`. Without the diet and
 * without `energy` the energy is the first thing of the day, so it is large.
 */
export function dayValues() {
  const table = h('div', { id: 'day-table', class: 'day-nutrition', hidden: true });
  const word = h('span', {}, 'Víc');
  const more = h('button', { type: 'button', class: 'eaten-more', 'aria-expanded': 'false', 'aria-controls': 'day-table', 'data-focus': 'day-table', onclick: () => {
    table.hidden = !table.hidden;
    more.setAttribute('aria-expanded', String(!table.hidden));
    word.textContent = table.hidden ? 'Víc' : 'Míň';
  } }, word, h('span', { class: 'visually-hidden' }, ' hodnot dne'), icon('open'));
  const values = h('dl', { class: 'values' });
  const element = h('div', { class: 'eaten' }, h('div', { class: 'eaten-head' }, more, values), table);

  const draw = (day, { waiting, uncounted, counting, energy, when }) => {
    const { diet, target } = day;
    const { values: eaten, isPartly, isAny } = eatenOf(day, waiting, uncounted);
    const isFirst = !diet && !energy;
    const isEnergyKnown = knownOf(eaten.kcal, kcal, isPartly) !== UNKNOWN;
    /** "Aspoň" once over all of them, else each would be too long to stand next to the others. */
    const isAtLeast = isPartly && isEnergyKnown;
    const say = (name, write) => (isAtLeast ? leastIn('visually-hidden', eaten[name], write, true) : knownOf(eaten[name], write, isLeast(eaten, name, isPartly)));
    /** The unit is said by the goal; without a value the goal alone would say nothing. */
    const one = (label, name, goal, limit = null) => {
      const isCompared = goal && knownOf(eaten[name], grams, isPartly) !== UNKNOWN;
      const write = (value) => grams(value, limit);
      return h('div', {},
        h('dt', {}, label),
        h('dd', {}, say(name, isCompared ? (value) => withoutUnit(write(value)) : write), isCompared && against(limit === null ? grams(goal) : `${number(limit)}\u00a0g`),
          goal && bar(eaten[name], goal, limit !== null)));
    };
    const goalOfEnergy = target && !energy ? kcal(target.kcal) : null;
    const amount = [say('kcal', (value) => withoutUnit(kcal(value)))];
    const energyDetails = isFirst
      ? [h('dd', { class: 'left-amount' }, h('strong', {}, isEnergyKnown ? [amount, ' ', h('span', {}, 'kcal')] : h('span', {}, UNKNOWN))),
        h('dd', { class: 'eaten-rest' }, isEnergyKnown && h('span', {}, kilojoules(eaten.kcal)), goalOfEnergy && h('span', {}, outOf(goalOfEnergy)))]
      : [h('dd', { class: 'eaten-amount' }, h('strong', {}, isEnergyKnown ? amount : UNKNOWN), isEnergyKnown && [' ', h('small', {}, 'kcal'), ' ', h('small', { class: 'eaten-joules' }, `(${kilojoules(eaten.kcal)})`)],
        isEnergyKnown && goalOfEnergy && against(goalOfEnergy))];

    more.hidden = !isAny;
    values.replaceChildren(
      h('div', { class: `eaten-energy ${isFirst ? 'left' : ''}` },
        h('dt', { class: 'left-eaten' }, [`Snědeno${isAtLeast ? ' aspoň' : ''}`, counting].filter(Boolean).join(', ')),
        energyDetails,
        diet && energy && h('dd', { class: 'eaten-line' }, energyLine(energy, when)),
        target && h('dd', { class: 'eaten-line', 'aria-hidden': 'true' }, bar(eaten.kcal, target.kcal))),
      diet ? one('Tuky', 'fat_high', diet.limits.day, diet.limits.day) : one('Tuky', 'fat', target?.fat),
      one('Bílkoviny', 'protein', target?.protein),
      one('Sacharidy', 'carbs', target?.carbs),
      one('Vláknina', 'fiber', target?.fiber));
    table.replaceChildren(...(isAny ? [
      nutritionTable([{ name: 'Celkem', values: eaten, limit: diet?.limits.day }], { caption: 'Výživové hodnoty dne', isPartly }),
      h('p', { class: 'hint' }, 'Hodnoty jsou odhad.')] : []));
  };
  return { element, draw };
}

/**
 * What the `entries` of one sitting had, null when nobody knows any of it. `fat`
 * is the sum of it as the server says it, false without the diet, `limit` the
 * one to compare it with or null. Without `isWhole` something eaten is in no sum.
 */
export function sittingWords(entries, { fat, limit, isWhole }) {
  const known = entries.filter(isKnown);
  if (known.length === 0) return null;
  const isPartly = known.some(isPartlyKnown);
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
