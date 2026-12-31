// "Pestrost": which groups of food the whole days had, by the names of the
// items. At most one sentence about it, which the server chooses, and no mark,
// colour or goal: what is not in the records may still have been eaten. The
// rules are in docs/api.md, "How varied the food was".

import { h } from '../dom.js';
import { grams, inCount, named, outOf, plural } from '../format.js';

/** What the groups are called and what is generally true about such food; it says nothing about the person. */
const GROUPS = {
  vegetables: ['Zelenina', 'hlavně vitamin C a\u00a0vláknina'],
  fruit: ['Ovoce', 'hlavně vitamin C a\u00a0vláknina'],
  legumes: ['Luštěniny', 'vláknina, kyselina listová, draslík, železo, hořčík'],
  nuts: ['Ořechy a\u00a0semínka', 'vláknina, tuk hlavně nenasycený'],
  dairy: ['Mléčné', 'vápník, vitamin B12 a\u00a0B2'],
  eggs: ['Vejce', 'vitamin D, B12, selen'],
  fish: ['Ryby', 'vitamin B12, selen, tučné i\u00a0vitamin D'],
  meat: ['Maso', 'vitamin B12, zinek, selen'],
  sides: ['Přílohy a\u00a0pečivo', 'energie, celozrnné i\u00a0vláknina'],
};
/** The groups that the server may say to be missing: "není žádná ryba", "jestli byla". */
const MISSING = {
  vegetables: ['není', 'žádná zelenina', 'byla'],
  fruit: ['není', 'žádné ovoce', 'bylo'],
  legumes: ['nejsou', 'žádné luštěniny', 'byly'],
  fish: ['není', 'žádná ryba', 'byla'],
};

const daysWords = (count, days) => `${plural(count, 'den', 'dny', 'dnů')} ${outOf(days)}`;
const capital = (word) => `${word[0].toLocaleUpperCase('cs')}${word.slice(1)}`;

function saidWords({ says, days, groups, group, repeated }, present) {
  if (says === 'varied') return [h('p', {}, `Jíš pestře. V\u00a0zápisech je ${present}.`)];
  if (says === 'repeated') return [h('p', {}, `${capital(repeated.food)}: k\u00a0obědu nebo večeři ${inCount(repeated.days)}\u00a0dnech ${outOf(days)}.`)];
  if (says !== 'without' || !groups) return [];
  const [verb, none, was] = MISSING[group];
  return [
    h('p', {}, `Za ${days}\u00a0celých dnů ${verb} v\u00a0zápisech ${none}.`),
    h('p', { class: 'hint' }, `Jestli ${was}, stačí u\u00a0jídla opravit název položky.`),
  ];
}

/**
 * The card of the overview. `data` is `variety` of the answer of
 * `api.nourishment`; one that an older version kept has none. Null also without
 * any whole day, which is said next to the averages. Whether it `isOpen` the
 * screen knows, `toggled` tells it.
 */
export function varietyCard(data, isOpen, toggled) {
  if (!data?.days) return null;
  const { days, enough, groups, plants, unclear, idea } = data;
  const heading = h('h2', {}, 'Pestrost');
  if (!enough) return h('section', {}, heading, h('p', { class: 'hint' }, 'Ukáže se, až bude v\u00a0tomhle období zapsaných aspoň 5\u00a0celých dnů.'));
  const present = `${groups.filter((one) => one.days > 0).length} ${outOf(groups.length)}\u00a0skupin potravin`;
  return h('section', {}, h('details', { class: 'variety', open: isOpen, ontoggle: ({ target }) => toggled(target.open) },
    h('summary', {}, heading, h('p', {}, `${present}, ${plural(plants, 'různá rostlina', 'různé rostliny', 'různých rostlin')}`)),
    saidWords(data, present),
    idea && h('p', {}, `Na zkoušku: ${named(idea.title)} má nejvýš ${grams(idea.fat_high)} tuku.`),
    unclear && h('p', {}, 'U\u00a0části jídel není z\u00a0názvu poznat, co v\u00a0nich bylo.'),
    h('h3', {}, 'Skupiny a\u00a0co přinášejí'),
    h('ul', { class: 'groups' }, groups.map(({ group, days: count }) => h('li', {}, `${GROUPS[group][0]}: ${daysWords(count, days)}`, h('small', {}, GROUPS[group][1])))),
    h('p', { class: 'hint' }, `Za ${days}\u00a0celých zapsaných dnů bez dneška, podle názvů položek. Je to odhad, ne hodnocení.`)));
}
