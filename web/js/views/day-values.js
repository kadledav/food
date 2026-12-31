// What a day, a sitting and a meal say about energy and the other values. The
// fat of who watches it stands elsewhere, first and larger; here it is one of
// them. Unknown is never a zero, and of a part only "at least" is said.

import { energyLine } from '../energy.js';
import { h, icon } from '../dom.js';
import { grams, kcal, kilojoules, number, outOf } from '../format.js';
import { COUNTED, sumOf } from '../nutrients.js';
import { knownOf, nutritionTable, UNKNOWN } from '../nutrition-table.js';

const isKnown = ({ items }) => items.length > 0;
const isPartlyKnown = ({ unknown }) => unknown?.length > 0;
const isLeast = ({ at_least: partly = [] }, name, isPartly) => isPartly || partly.includes(name);

/** The values of the day `present`; `waiting` are those of what it only counts in, `uncounted` as from `uncountedWords`. */
function eatenOf({ entries, missing, totals }, waiting, uncounted) {
  const eaten = [...entries.filter(isKnown).map((entry) => entry.totals), ...waiting];
  // What is counted with is the number of the head of the day; it does not have the rest.
  const values = sumOf(eaten);
  for (const name of COUNTED) if (values[name] !== null) values[name] = totals[name];
  return { values, isPartly: missing > 0 || Boolean(uncounted?.isMeal), isAny: eaten.length > 0 };
}

/** How much of the goal it is; decorative, the same is said in words. More than a goal is no fault, more than a limit is. */
function bar(value, goal, isLimit = false) {
  const element = h('span', { class: `share ${isLimit && value > goal ? 'over' : ''}`, 'aria-hidden': 'true' }, h('i'));
  element.firstChild.style.width = `${Math.min(100, ((value ?? 0) / goal) * 100)}%`;
  return element;
}

/**
 * The classic overview of what was eaten on the day, against the goal when there
 * is one. A tap anywhere on it unfolds the whole table under it. Returns
 * {element, draw}: the same element stays, so that neither a tap nor the open
 * table is lost when the day is drawn again.
 *
 * `draw` takes the day, `waiting` and `uncounted` as above, `counting`, the words
 * about meals that are just being counted, `energy`, what is watched, and `when`,
 * both as for `energyLine`. Without the diet and without `energy` the energy is
 * the first thing of the day, so it is large.
 */
export function dayValues() {
  const said = h('p', { class: 'left-eaten' });
  const table = h('div', { id: 'day-table', class: 'day-nutrition', hidden: true });
  const word = h('span', {}, 'Víc');
  const more = h('button', { type: 'button', class: 'eaten-more', 'aria-expanded': 'false', 'aria-controls': 'day-table', 'data-focus': 'day-table', onclick: () => {
    table.hidden = !table.hidden;
    more.setAttribute('aria-expanded', String(!table.hidden));
    word.textContent = table.hidden ? 'Víc' : 'Míň';
  } }, word, h('span', { class: 'visually-hidden' }, ' hodnot dne'), icon('open'));
  const values = h('dl', { class: 'values' });
  const element = h('div', { class: 'eaten' }, h('div', { class: 'eaten-head' }, h('div', { class: 'eaten-line' }, said, more), values), table);

  const draw = (day, { waiting, uncounted, counting, energy, when }) => {
    const { diet, target } = day;
    const { values: eaten, isPartly, isAny } = eatenOf(day, waiting, uncounted);
    const isFirst = !diet && !energy;
    /** "Aspoň" once over all of them, else each would be too long to stand next to the others. */
    const isAtLeast = isPartly && knownOf(eaten.kcal, kcal, true) !== UNKNOWN;
    const least = (name, write) => {
      const text = knownOf(eaten[name], write, isLeast(eaten, name, isPartly));
      return isAtLeast && text !== UNKNOWN ? [h('span', { class: 'visually-hidden' }, 'aspoň '), write(eaten[name])] : text;
    };
    const one = (label, name, goal, { limit = null } = {}) => h('div', {},
      h('dt', {}, label),
      h('dd', {}, least(name, (value) => grams(value, limit)), goal && h('small', {}, outOf(limit === null ? grams(goal) : `${number(limit)}\u00a0g`)), goal && bar(eaten[name], goal, limit !== null)));

    said.textContent = [`Snědeno${isAtLeast ? ' aspoň' : ''}`, counting].filter(Boolean).join(', ');
    more.hidden = !isAny;
    const isEnergyKnown = knownOf(eaten.kcal, kcal, isPartly) !== UNKNOWN;
    const goal = diet && energy ? energyLine(energy, when) : target && !energy && h('span', { class: 'eaten-goal' }, outOf(kcal(target.kcal)));
    values.replaceChildren(
      h('div', { class: `eaten-energy ${isFirst ? 'left' : ''}` },
        h('dt', { class: 'visually-hidden' }, 'Energie'),
        h('dd', {},
          h('span', { class: isFirst ? 'left-amount' : 'eaten-amount' }, h('strong', {}, isEnergyKnown ? [least('kcal', (value) => kcal(value).replace(/\D+$/, '')), ' ', h('span', {}, 'kcal')] : h('span', {}, UNKNOWN))),
          isEnergyKnown && h('span', { class: 'eaten-joules' }, kilojoules(eaten.kcal)),
          goal,
          target && bar(eaten.kcal, target.kcal))),
      ...(diet ? [one('Tuky', 'fat_high', diet.limits.day, { limit: diet.limits.day })] : [one('Tuky', 'fat', target?.fat)]),
      one('Bílkoviny', 'protein', target?.protein),
      one('Sacharidy', 'carbs', target?.carbs),
      one('Vláknina', 'fiber', target?.fiber));
    table.replaceChildren(...(isAny ? [
      nutritionTable([{ name: 'Celkem', values: eaten, limit: diet?.limits.day }], { caption: 'Výživové hodnoty dne', isPartly }),
      h('p', { class: 'hint' }, 'Hodnoty jsou odhad.')] : []));
  };
  return { element, draw };
}

/** The energy of the `entries` of one sitting, null when nobody knows any of it; without `isWhole` something eaten at it is in no sum. */
export function sittingEnergy(entries, isWhole) {
  const known = entries.filter(isKnown);
  if (known.length === 0) return null;
  const { kcal: energy } = sumOf(known.map(({ totals }) => totals));
  return energy > 0 || isWhole ? kcal(energy) : null;
}

/** The second line of a meal: what the number at its side is not. That one is the fat for who watches it, else the energy. */
export function mealValues(entry, isOnDiet) {
  const say = (name, write) => knownOf(entry.totals[name], write, isLeast(entry.totals, name, isPartlyKnown(entry)));
  const parts = [isOnDiet ? say('kcal', kcal) : `tuky ${say('fat', grams)}`, `bílkoviny ${say('protein', grams)}`, `sacharidy ${say('carbs', grams)}`];
  return h('span', { class: 'meal-values' }, parts.map((part, index) => [h('span', {}, `${part.replaceAll(' ', '\u00a0')}${index < parts.length - 1 ? ',' : ''}`), ' ']));
}
