// What a usual day of a period had: all values as a label has them, next to
// the goals, and what the energy came from. No marks: less or more than a goal
// is only a number here. Only of whole days, the numbers are the server's.

import { h } from '../dom.js';
import { grams, kcal, listed, outOf, plural } from '../format.js';
import { DETAILS } from '../nutrients.js';
import { nutritionTable } from '../nutrition-table.js';
import { averageOf, fatAim } from './period-words.js';

/** What is seen at once, the rest is one tap away. */
const MAIN = ['kcal', 'fat', 'carbs', 'fiber', 'protein'];
/** The unsaturated fat is not there: it is counted from two values, and these may be of different days. */
const ALL = ['kcal', 'fat', 'saturated_fat', 'carbs', 'sugars', 'fiber', 'protein', 'salt'];
const DETAIL_NAMES = { saturated_fat: 'nasycené tuky', sugars: 'cukry', salt: 'sůl' };

const sentence = (words) => `${words[0].toLocaleUpperCase('cs')}${words.slice(1)}.`;

/** On how many days the details stand, when it is not on all of them, or why they are not told. */
function detailWords({ complete, details }) {
  const untold = DETAILS.filter((name) => details[name] === null);
  const partly = DETAILS.filter((name) => !untold.includes(name) && details.days[name] < complete);
  const counts = [...new Set(partly.map((name) => details.days[name]))];
  const fewDays = [...new Set(untold.map((name) => details.days[name]))];
  const names = (some) => listed(some.map((name) => DETAIL_NAMES[name]));
  const said = counts.map((count, index) => {
    const some = partly.filter((name) => details.days[name] === count);
    // Only the salt alone is one thing.
    return `${names(some)}${index > 0 ? '' : some.length === 1 && some[0] === 'salt' ? ' je průměr' : ' jsou průměr'} jen ${outOf(count)}${index > 0 ? '' : '\u00a0celých dnů'}`;
  });
  return [
    counts.length > 0 && `${sentence(said.join(', '))} V\u00a0ostatních chybí u\u00a0velké části jídla.`,
    ...fewDays.map((count) => {
      const some = names(untold.filter((name) => details.days[name] === count));
      return sentence(count === 0 ? `${some} u\u00a0velké části jídla neznáme, nízké číslo by klamalo` : `${some} známe jen u\u00a0${plural(count, 'celého dne', 'celých dnů', 'celých dnů')}, průměr by nic neřekl`);
    }),
  ].filter(Boolean).join(' ');
}

/** The goals as a column of the table; what the diet watches has a limit instead. */
function goals({ fat_limit: limit, target }) {
  const said = target ? { kcal: kcal(target.kcal), carbs: grams(target.carbs), fiber: grams(target.fiber), protein: grams(target.protein) } : {};
  const fat = fatAim({ fat_limit: limit, target });
  if (fat) said.fat = limit === null ? grams(fat.value) : fat.text;
  return Object.keys(said).length > 0 && { name: target ? 'Cíl' : 'Limit', said };
}

/**
 * The parts of a card, when there are `enough` whole days in `all`. `period`
 * has the limit and the target, `name` is over the averages, `isFiberSure` is
 * false when some food may only not say its fiber. Whether all rows are shown
 * (`isWhole`) the screen knows, `toggled` tells it. Of an older answer, which
 * does not say how the details stand, there are only the others.
 */
export function averagesTable(all, period, { name, isFiberSure, isWhole, toggled }) {
  const average = averageOf(all);
  const values = isFiberSure ? average : { ...average, at_least: [...average.at_least, 'fiber'] };
  const aims = goals(period);
  const hasDetails = all.details !== undefined;
  const words = hasDetails && isWhole && detailWords(all);
  const rows = isWhole && hasDetails ? ALL : MAIN;
  return [
    nutritionTable([{ name, values, limit: period.fat_limit }, ...(aims ? [aims] : [])], { only: rows }),
    rows.some((name) => values[name] !== null && values.at_least.includes(name)) && h('p', { class: 'hint' }, '„Aspoň“ má hodnota, kterou některé jídlo neuvádí.'),
    words && h('p', { class: 'hint' }, words),
    hasDetails && h('button', { type: 'button', class: 'link', 'data-focus': 'all-values', 'aria-expanded': String(isWhole), onclick: () => toggled(!isWhole) }, isWhole ? 'Méně hodnot' : 'Všechny hodnoty'),
  ];
}

const PARTS = [['fat', 'tuk'], ['carbs', 'sacharidy'], ['protein', 'bílkoviny'], ['rest', 'ostatní']];

/** So much of the energy should be from fat, in per cent: EFSA, see the sources of L15 in docs/requirements.md. */
const LEAST_FAT = 20;

/**
 * What the energy came from, a part of the same card; null when there are too
 * few days for it. The bar and the sum of 100 are of the likely fat, but how
 * much it may have been stands there too: the limit counts with that.
 */
export function energyFrom({ enough, energy_from: shares }, isOnDiet) {
  if (!enough || !shares) return null;
  // All of them together are 100.
  const parts = PARTS.filter(([name]) => name !== 'rest' || shares.rest > 0);
  const said = { ...shares, fat: shares.fat_high > shares.fat ? `${shares.fat}\u00a0až\u00a0${shares.fat_high}` : shares.fat };
  const bar = parts.map(([name]) => {
    const part = h('i', { class: `from-${name}` });
    part.style.flexGrow = shares[name];
    return part;
  });
  return h('div', { class: 'energy-from' }, h('h3', {}, 'Z\u00a0čeho byla energie'),
    h('div', { class: 'energy-bar', 'aria-hidden': 'true' }, bar),
    h('p', {}, parts.map(([name, title], index) => [
      h('span', {}, h('i', { class: `from-${name}`, 'aria-hidden': 'true' }), `${title} ${said[name]}\u00a0%${index < parts.length - 1 ? ',' : ''}`), ' '])),
    h('p', { class: 'hint' }, `Zdravým dospělým doporučuje evropský úřad EFSA 45 až 60\u00a0% ze sacharidů a\u00a0${LEAST_FAT} až 35\u00a0% z\u00a0tuku.`,
      isOnDiet && ` Při dietě platí limit od lékaře${shares.fat_high < LEAST_FAT ? ` a\u00a0méně než ${LEAST_FAT}\u00a0% z\u00a0tuku není chyba` : ''}.`,
      shares.rest > 0 && ' Ostatní je vláknina, alkohol a\u00a0nepřesnost odhadu.'));
}
