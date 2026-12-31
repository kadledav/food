// The values that a chart of "Přehled" can show, one at a time, and how to say
// them. The numbers are the server's; what most of the food does not say is a
// gap in the chart, never a low column.

import { h } from '../dom.js';
import { finely, grams, gramsOf, kcal, plural } from '../format.js';
import { DETAILS } from '../nutrients.js';
import { mostFat } from '../parts.js';
import { fatAim, fatOf } from './period-words.js';

/** Its name, and how it is said after a number. */
const NAMES = {
  fat: ['Tuk', 'tuku'],
  kcal: ['Energie', ''],
  carbs: ['Sacharidy', 'sacharidů'],
  protein: ['Bílkoviny', 'bílkovin'],
  fiber: ['Vláknina', 'vlákniny'],
  saturated_fat: ['Nasycené tuky', 'nasycených tuků'],
  sugars: ['Cukry', 'cukrů'],
  salt: ['Sůl', 'soli'],
};

/** What is looked at first: the fat by who watches it, the energy by the others. */
export const firstMeasure = ({ fat_limit: limit }) => (limit === null ? 'kcal' : 'fat');

/** Can it be shown? An older answer of the server does not say how the details stand. */
export const isTold = (name, { all }) => !DETAILS.includes(name) || all.details !== undefined;

/** Chooses one of them. `choose` gets its name; the element stays the same one, `show` says which one of the `period` is shown. */
export function measurePicker(choose) {
  const options = Object.entries(NAMES).map(([name, [title]]) => h('option', { value: name }, title));
  const element = h('select', { 'aria-label': 'Hodnota v\u00a0grafu', 'data-focus': 'shown-value', onchange: () => choose(element.value) },
    options);
  return { element, show: (name, period) => {
    for (const option of options) option.disabled = !isTold(option.value, period);
    element.value = name;
  } };
}

/**
 * One value of a period {fat_limit, target}. What it is asked about is `one`
 * day, or an average or a sum of some:
 *   title, aim     as the chart needs them; `aim` {value, text} or null
 *   isDetail       may the food not say it?
 *   of             the number, null when it is not known
 *   isAtLeast      may there be more of it?
 *   isOver         is it over the limit? Only the fat has one, a target is no limit.
 *   words          "215 g sacharidů", "až 64 g tuku" when it is the upper estimate; the fat with `aim` {value, isOf} stays on its side, and says also "z 50 g"
 */
export function measureOf(name, { fat_limit: limit, target }) {
  const [title, counted] = NAMES[name];
  const isFat = name === 'fat';
  const isDetail = DETAILS.includes(name);
  const goal = target?.[name];
  const write = name === 'kcal' ? kcal : name === 'salt' ? (value) => finely(value, 2) : grams;
  const isUntold = (one) => one.untold?.includes(name) || one[name] == null;
  const isAtLeast = (one) => isDetail && !isUntold(one) && one.at_least?.includes(name) === true;
  const of = (one) => (isFat ? fatOf(one, limit) : isUntold(one) ? null : one[name]);
  /** The likely fat stands nearby, so the upper estimate says what it is. */
  const fatWords = (one, aim) => {
    const most = limit === null ? grams(one.fat, aim?.value) : mostFat(one, aim?.value);
    return aim?.isOf ? `${most.startsWith('až') ? 'až\u00a0' : ''}${gramsOf(fatOf(one, limit), aim.value)}` : most;
  };
  return {
    name, title, isDetail, of, isAtLeast,
    aim: isFat ? fatAim({ fat_limit: limit, target }) : goal === undefined ? null : { value: goal, text: `cíl ${write(goal)}` },
    isOver: (one) => isFat && limit !== null && one.fat_high > limit,
    words: (one, aim) => {
      const value = of(one);
      if (value === null) {
        // Of a week it may be known on a day or two.
        const count = one.days?.[name] ?? 0;
        return `${title.toLocaleLowerCase('cs')} ${count > 0 ? `známe jen u\u00a0${plural(count, 'celého dne', 'celých dnů', 'celých dnů')}` : 'u\u00a0velké části jídla neznáme'}`;
      }
      const amount = isFat ? fatWords(one, aim) : write(value);
      return [isAtLeast(one) && 'aspoň', amount, counted].filter(Boolean).join(' ');
    },
  };
}
