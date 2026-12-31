// "Pestrost": which groups of food the whole days had, by the names of the
// items. At most one sentence about it, which the server chooses, and no mark,
// colour or goal. It describes and never advises: what the names do not tell
// may still have been eaten. The rules are in docs/api.md, "How varied the food
// was".

import { h } from '../dom.js';
import { inCount, outOf, plural } from '../format.js';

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
/** Not "0 dní", which would sound like a finding. */
const daysWords = (count, days) => (count ? `${plural(count, 'den', 'dny', 'dnů')} ${outOf(days)}` : 'v\u00a0názvech nic');
const capital = (word) => `${word[0].toLocaleUpperCase('cs')}${word.slice(1)}`;

function saidWords({ says, days, repeated }, present) {
  if (says === 'varied') return `Jíš pestře. V\u00a0zápisech je ${present}.`;
  if (says === 'repeated') return `${capital(repeated.food)}: k\u00a0obědu nebo večeři ${inCount(repeated.days)}\u00a0dnech ${outOf(days)}.`;
  return null;
}

/**
 * The card of the overview. `data` is `variety` of the answer of
 * `api.nourishment`; one that an older version kept has none. Null also without
 * any whole day, which is said next to the averages. Whether it `isOpen` the
 * screen knows, `toggled` tells it.
 */
export function varietyCard(data, isOpen, toggled) {
  if (!data?.days) return null;
  const { days, enough, groups, plants, unclear } = data;
  const heading = h('h2', {}, 'Pestrost');
  if (!enough) return h('section', {}, heading, h('p', { class: 'hint' }, 'Ukáže se, až bude v\u00a0tomhle období zapsaných aspoň 5\u00a0celých dnů.'));
  const present = `${groups.filter((one) => one.days > 0).length} ${outOf(groups.length)}\u00a0skupin potravin`;
  const said = saidWords(data, present);
  return h('section', {}, h('details', { class: 'variety', open: isOpen, ontoggle: ({ target }) => toggled(target.open) },
    h('summary', {}, heading, h('p', {}, `${present}, ${plural(plants, 'různá rostlina', 'různé rostliny', 'různých rostlin')}`)),
    said && h('p', {}, said),
    unclear && h('p', {}, 'U\u00a0části jídel není z\u00a0názvu poznat, co v\u00a0nich bylo.'),
    h('h3', {}, 'Skupiny a\u00a0co přinášejí'),
    h('ul', { class: 'groups' }, groups.map(({ group, days: count }) => h('li', {}, `${GROUPS[group][0]}: ${daysWords(count, days)}`, h('small', {}, GROUPS[group][1])))),
    h('p', { class: 'hint' }, `Za ${days}\u00a0celých zapsaných dnů bez dneška. Je to odhad podle názvů položek. Když je název moc obecný nebo nesedí, můžeš ho u\u00a0jídla opravit.`)));
}
