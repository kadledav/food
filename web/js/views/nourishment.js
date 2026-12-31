// "Vláknina a pravidelnost": what there should be enough of, in numbers. No
// praise and no blame; eating little or long nights are never a success. What
// the numbers count is in docs/api.md, "Fiber, protein and regular meals".

import { h } from '../dom.js';
import { clock, grams, longDay, number, outOf, plural, shortDay, tied } from '../format.js';

/** "12 a půl hodiny": nobody eats by minutes. */
function hoursWords(hours) {
  const halves = Math.round(hours * 2);
  const whole = Math.floor(halves / 2);
  return halves % 2 ? `${whole} a\u00a0půl hodiny` : plural(whole, 'hodinu', 'hodiny', 'hodin');
}

/** "19 g", or "aspoň 19 g" when some food may only not say its fiber. */
const least = ({ average, maybe_missing: silent }) => `${silent > 0 ? 'aspoň ' : ''}${grams(average)}`;
const silentWords = ({ maybe_missing: silent }) => (silent > 0 ? ` U\u00a0${plural(silent, 'potraviny', 'potravin', 'potravin')} vláknina není uvedená, mohlo jí být víc.` : '');
const aim = (target, word) => (target === null ? '' : `, cíl ${word}${grams(target)}`);

/** How much of the target there was. Decorative, the words say the same. */
function bar({ average, target }) {
  const part = h('i', {});
  part.style.width = `${Math.min(100, (average / target) * 100)}%`;
  return h('div', { class: 'share', 'aria-hidden': 'true' }, part);
}

/** "v 5", "ve 4": ve dvou, třech, čtyřech, dvanácti, dvaceti. */
function inCount(count) {
  const first = count >= 20 ? Math.floor(count / 10) : count % 10;
  return `${first >= 2 && first <= 4 ? 've' : 'v'}\u00a0${count}`;
}

/** One that is not there may only not be written. */
function breakfastWords({ breakfast: { days: count }, days }) {
  if (count === 0) return 'Snídaně není zapsaná ani jednou.';
  return `Snídaně zapsaná ${inCount(count)} ${outOf(plural(days, 'dne', 'dnů', 'dnů'))}.`;
}

/** The numbers while it is folded: "Vláknina 12 z 25 g, bílkoviny 80 z 95 g". */
const shortWords = ({ fiber, protein }) => [['Vláknina', least(fiber), fiber.target], ['bílkoviny', grams(protein.average), protein.target]]
  .map(([name, had, target]) => `${name} ${had}${target === null ? '' : ` z\u00a0${grams(target)}`}`).join(', ');

/** The card of the overview; `data` is the answer of `api.nourishment`. Whether it `isOpen` the screen knows, `toggled` tells it. */
export function nourishmentCard(data, isOpen, toggled) {
  const { days, enough, fiber, protein, night, pause, idea, too_little: isLittle } = data;
  const heading = h('h2', {}, 'Vláknina a\u00a0pravidelnost');
  if (!enough) return h('section', {}, heading, h('p', { class: 'hint' }, 'Ukáže se, až budou v\u00a0tomhle období zapsané aspoň 3\u00a0celé dny.'));
  // Folded: the overview is long, and this is nothing to act on every day.
  return h('section', {}, h('details', { class: 'nourishment', open: isOpen, ontoggle: ({ target }) => toggled(target.open) },
    h('summary', {}, heading, h('p', {}, shortWords(data))),
    h('p', {}, h('strong', {}, 'Vláknina '), `v\u00a0průměru ${least(fiber)}${aim(fiber.target, 'je ')}.${silentWords(fiber)}`),
    fiber.target !== null && bar(fiber),
    h('p', {}, h('strong', {}, 'Bílkoviny '), `v\u00a0průměru ${grams(protein.average)}${aim(protein.target, 'je ')}.`),
    protein.target !== null && bar(protein),
    // With too little food only eating more is advised, and that is said elsewhere.
    h('p', {}, `${breakfastWords(data)}${night && !isLittle ? ` Noc bez jídla trvá obvykle ${hoursWords(night.usual_hours)}.` : ''}`),
    idea && h('div', {},
      h('p', {}, `Na zkoušku: „${tied(idea.title)}“ má ${grams(idea.fiber)} vlákniny a\u00a0nejvýš ${grams(idea.fat_high)} tuku.`),
      // BDA and EFSA, see the sources of L12 in docs/requirements.md.
      h('p', { class: 'hint' }, 'Vlákninu přidávej postupně a\u00a0k\u00a0ní pij.')),
    fiber.sources.length > 0 && h('h3', {}, 'Odkud byla vláknina'),
    fiber.sources.length > 0 && h('ul', { class: 'sources' }, fiber.sources.map(({ title, fiber: amount, count, entry }) => h('li', {},
        h('a', { href: `#/entries/${entry.date}/${entry.id}` }, h('strong', {}, title), h('span', {}, `${grams(amount)} vlákniny${count > 1 ? `, ${count}krát` : ''}`))))),
    pause && !isLittle && h('p', { class: 'hint' }, `Nejdelší pauza mezi jídly: ${longDay(pause.date)}, ${clock(pause.from)} až ${clock(pause.to)}.`),
    h('p', { class: 'hint' }, `Za ${plural(days, 'celý zapsaný den', 'celé zapsané dny', 'celých zapsaných dní')} bez dneška, podle časů v\u00a0zápisu.`)));
}

/** The same for the paper of a doctor, null when there is too little to tell. */
export function nourishmentPart({ nourishment }) {
  if (!nourishment?.enough) return null;
  const { fiber, protein, night, pause } = nourishment;
  return h('section', {}, h('h3', {}, 'Vláknina a\u00a0pravidelnost'),
    h('p', {}, `Průměr celých dnů: vláknina ${least(fiber)}${aim(fiber.target, '')}; bílkoviny ${grams(protein.average)}${aim(protein.target, '')}.${silentWords(fiber)}`),
    h('p', {}, breakfastWords(nourishment),
      night && ` Noc bez jídla obvykle ${number(night.usual_hours)}\u00a0h, nad 12\u00a0h ${night.over_12} ${outOf(plural(night.counted, 'noci', 'nocí', 'nocí'))}.`,
      pause && ` Nejdelší pauza mezi jídly ${number(pause.hours)}\u00a0h (${shortDay(pause.date).replaceAll(' ', '\u00a0')} ${clock(pause.from)} až ${clock(pause.to)}).`),
    h('p', { class: 'fine' }, 'Podle časů v\u00a0zápisu. Noc se počítá jen mezi zapsanou večeří a\u00a0snídaní.'));
}
