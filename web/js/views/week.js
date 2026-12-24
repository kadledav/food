// The last finished week: what went well first, then one thing to try. Eating
// little is never a success here, only asked about.

import { h } from '../dom.js';
import { grams, kcal, kilograms, plural, shortDay, tied } from '../format.js';
import { isLosing } from '../person.js';
import { toMeal } from '../verdict.js';

/** A smaller difference of the averages is not worth a word, in grams. */
const NOTABLE_FAT = 2;

const ofDays = (days, complete) => (days === complete ? `každý z\u00a0${complete} celých zapsaných dní` : `${days} z\u00a0${complete} celých zapsaných dní`);

/** At most two sentences. */
function wentWell({ written, complete, fat, energy, change }, onDiet) {
  const enoughFood = !energy?.low;
  return [
    fat?.days > 0 && `Tuk se vešel do ${onDiet ? 'limitu' : 'cíle'} ${ofDays(fat.days, complete)}.`,
    onDiet && enoughFood && change?.fat <= -NOTABLE_FAT && `Na den bylo v\u00a0průměru o\u00a0${grams(-change.fat)} tuku míň než týden předtím.`,
    isLosing() && enoughFood && energy?.days > 0 && `Energie byla v\u00a0cíli ${ofDays(energy.days, complete)}.`,
    `Zapsané ${written === 7 ? 'jsou všechny dny' : `${written < 5 ? 'jsou' : 'je'} ${plural(written, 'den', 'dny', 'dní')}`}, je z\u00a0čeho vycházet.`,
  ].filter(Boolean).slice(0, 2);
}

function toTry({ complete, fat, energy, swap, fat_sources: [source] }) {
  if (energy?.low > 0) return `${plural(energy.low, 'den má', 'dny mají', 'dní má')} zapsaného hodně málo jídla. Možná se jen něco nezapsalo. Jestli ne, klidně si dopřej víc, jídla má být dost.`;
  if (swap) return `${toMeal(swap.meal)} třeba ${tied(swap.to.title)} (${grams(swap.to.fat)} tuku) místo ${tied(swap.from.title)} (${grams(swap.from.fat)}). Obojí už v\u00a0jídelníčku máš.`;
  if (fat && fat.days < complete && source) return `Nejvíc tuku přineslo ${tied(source.title)}, ${grams(source.fat_high)}. Zkus menší porci nebo lehčí úpravu.`;
  if (isLosing() && energy && energy.days < complete) return `Energie byla v\u00a0průměru ${kcal(energy.average)} na den, cíl je ${kcal(energy.target)}.`;
  return null;
}

function weightLine({ weight }) {
  if (!isLosing() || !weight) return null;
  const { trend, per_week: change } = weight;
  const moved = change === null ? '' : Math.abs(change) < 0.05 ? ', skoro beze změny' : `, za týden o\u00a0${kilograms(Math.abs(change))} ${change < 0 ? 'míň' : 'víc'}`;
  return `Váha po vyhlazení ${kilograms(trend)}${moved}.`;
}

/** Null when nothing was written that week. */
export function weekSummary(summary, onDiet) {
  if (!summary || summary.written === 0) return null;
  const { from, to, enough, complete } = summary;
  const advice = enough && toTry(summary);
  const weight = weightLine(summary);
  return h('section', { class: 'week' },
    h('div', { class: 'heading' }, h('h2', {}, 'Minulý týden'), h('span', { class: 'hint' }, [from, to].map((day) => shortDay(day).replaceAll(' ', '\u00a0')).join(' až '))),
    enough ? [
      h('div', {}, h('h3', {}, 'Povedlo se'), wentWell(summary, onDiet).map((text) => h('p', {}, text))),
      advice && h('div', {}, h('h3', {}, 'Zkus příště'), h('p', {}, advice)),
    ] : h('p', { class: 'hint' }, `${complete === 0 ? 'Žádný den není zapsaný celý' : `Celé zapsané ${complete === 1 ? 'je' : 'jsou'} jen ${plural(complete, 'den', 'dny', 'dní')}`}, takže se toho nedá moc říct.`),
    weight && h('p', { class: 'hint' }, weight));
}
