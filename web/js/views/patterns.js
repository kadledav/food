// "Co se opakuje před potížemi": a count of what was eaten before them. It is
// no cause and no diagnosis, and it always says so.

import { h } from '../dom.js';
import { brief, grams, listed, named, outOf } from '../format.js';
import { FLAGS } from '../verdict.js';

const share = ({ times, before }) => `${before} ${outOf(times)}`;

const plainName = ({ name }) => name.trim().toLowerCase();

/** At most so many names in one sentence. */
const MOST_NAMES = 4;

const KIND = 'Druh jídla';
/** What is there, each thing once: [[heading, list]]. */
const lists = ({ meals, items, flags }) => [
  ['Jídla', meals],
  // A meal of one item would be there twice.
  ['Suroviny', items.filter((item) => !meals.some((meal) => plainName(meal) === plainName(item)))],
  [KIND, flags.map((one) => ({ ...one, name: FLAGS[one.flag] ?? one.flag }))],
].filter(([, list]) => list.length > 0);

/** Is there anything that repeats before the troubles? */
const stands = (patterns) => patterns.fat?.stands_out || lists(patterns).length > 0;

/**
 * The clearest one in one line with its count, null when nothing stands out:
 * a dish says the most, then what is in it. In each list the server puts first
 * what is the least likely by chance.
 */
export function strongest(patterns) {
  const [first] = lists(patterns).map(([, [one]]) => one);
  const one = first ?? (patterns.fat?.stands_out ? { name: `Jídla nad ${grams(patterns.fat.limit)} tuku`, ...patterns.fat.over } : null);
  return one && `${brief(one.name[0].toLocaleUpperCase('cs') + one.name.slice(1))}: ${one.before}krát ${outOf(one.times)} potom potíže`;
}

/** Empty when there is nothing to compare: "0 z 0" says nothing. */
function fatWords({ limit, over, within, average_before: before, average_others: others }) {
  return [
    over?.times > 0 && within?.times > 0 && `Jídla nad ${grams(limit)} tuku byla před potížemi ${share(over)}, ostatní ${share(within)}.`,
    before != null && others != null && `Před potížemi mělo jídlo v\u00a0průměru ${grams(before)} tuku, jinak ${grams(others)}.`,
  ].filter(Boolean).join(' ');
}

/** What is eaten nearly always cannot be judged, which is not the same as being innocent. */
function alwaysWords({ always = null }) {
  if (!always) return [];
  // A kind of food is a word, the others are names.
  const names = lists(always).flatMap(([heading, list]) => list.map(({ name }) => (heading === KIND ? name : named(name))));
  const said = names.length > MOST_NAMES ? [...names.slice(0, MOST_NAMES - 1), 'další'] : names;
  const all = listed(said);
  return [
    always.fat && 'Skoro každé jídlo je tu přes limit tuku, takže není s čím srovnávat.',
    said.length > 0 && `${all[0].toLocaleUpperCase('cs')}${all.slice(1)} ${said.length > 1 ? 'jsou' : 'je'} skoro u každého jídla v tu část dne, takže nejde poznat, jestli na tom záleží.`,
  ].filter(Boolean);
}

/**
 * What to say about the period. `numbers` adds the fat also when nothing about
 * it stands out, only as numbers.
 */
export function patternWords(patterns, { numbers = false } = {}) {
  const { troubles, minimum, window_hours: hours, fat } = patterns;
  const always = alwaysWords(patterns);
  const plain = numbers && fat && !fat.stands_out && fatWords(fat) && h('p', {}, fatWords(fat));
  if (!stands(patterns)) {
    return [
      always.length > 0 ? always.map((words) => h('p', {}, words)) : h('p', {}, 'Zatím nic nevyčnívá.'),
      troubles > 0 && h('p', { class: 'hint' }, troubles < minimum
        ? `Zapsané potíže: ${troubles}. Na porovnání jich musí být aspoň ${minimum}.`
        : `Zapsané potíže: ${troubles}. Porovnává se, co se jedlo před nimi a\u00a0co jindy.`),
      plain,
    ];
  }
  return [
    h('p', {}, 'Může to být náhoda. Je to jen počet, ne příčina: započítá se i\u00a0to, co se jedlo ve stejnou dobu.'),
    fat?.stands_out && h('div', {}, h('h3', {}, 'Tučná jídla'), h('p', {}, fatWords(fat))),
    lists(patterns).map(([title, list]) => h('div', {}, h('h3', {}, title),
      h('ul', { class: 'patterns' }, list.map(({ name, others, ...one }) => h('li', {},
        h('strong', {}, name),
        h('span', {}, `před potížemi ${share(one)}, jiná jídla ve stejnou část dne ${share(others)}`)))))),
    plain,
    always.map((words) => h('p', { class: 'hint' }, words)),
    h('p', { class: 'hint' }, `Počítá se jídlo označené Nesedlo mi to, nebo nejvýš ${hours}\u00a0h před potížemi bez jídla.`),
  ];
}
