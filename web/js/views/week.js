// The last finished week: what went well first, then one thing to try. Eating
// little is never a success here, only asked about.

import { h } from '../dom.js';
import { grams, kcal, kilograms, named, outOf, periodOfWeek, plural } from '../format.js';
import { eatenFat } from '../parts.js';
import { isLosing } from '../person.js';
import { toMeal } from '../verdict.js';

/** A smaller difference of the averages is not worth a word, in grams. */
const NOTABLE_FAT = 2;
/** So near to the lowest target, in kcal, less food is no advice. */
const NEAR_LOWEST = 150;

const ofDays = (days, complete) => (days === complete ? `každý ${outOf(complete)} celých zapsaných dní` : `${days} ${outOf(complete)} celých zapsaných dní`);

const writtenDays = (count) => (count >= 2 && count <= 4 ? `Zapsané jsou ${count}\u00a0dny` : count === 1 ? 'Zapsaný je 1\u00a0den' : `Zapsáno je ${count}\u00a0dní`);

/** Fewer days are nothing that went well. */
const isMost = (days, complete) => days * 2 > complete;

/**
 * At most two sentences. The fat and the energy went well only when it is
 * known that no day with a hole was over already; a summary kept by an older
 * version does not say it.
 */
function wentWell({ written, complete, fat, energy, change }, onDiet) {
  const isFatKnown = fat?.partly_over === 0;
  return [
    isFatKnown && isMost(fat.days, complete) && `Tuk se vešel do ${onDiet ? 'limitu' : 'cíle'} ${ofDays(fat.days, complete)}.`,
    isFatKnown && onDiet && change?.fat <= -NOTABLE_FAT && `Na den bylo v\u00a0průměru o\u00a0${grams(-change.fat)} tuku míň než týden předtím.`,
    isLosing() && energy?.partly_over === 0 && isMost(energy.days, complete) && `Energie byla v\u00a0cíli ${ofDays(energy.days, complete)}.`,
    `${written === 7 ? 'Zapsané jsou všechny dny' : writtenDays(written)}, je z\u00a0čeho vycházet.`,
  ].filter(Boolean).slice(0, 2);
}

/** By the word of the server: something lean after a day over the limit of fat. */
const EAT_MORE = {
  any: 'klidně si dopřej víc, jídla má být dost',
  lean: 'je to málo. Přidej něco netučného',
  unsure: 'je to málo',
};
/** From the strongest one. */
const STRENGTH = ['lean', 'any', 'unsure'];
/** The one advice of a screen with both the balance of the last days and the look back at the last week. */
export const strongerAdvice = (week, summary) => STRENGTH.find((one) => one === week.eat_more || (summary?.enough && one === summary.eat_more));
/** What is said next to too little food; without a word of the server, as when kept by an older version, nothing is advised. */
export const missingWords = (eatMore) => `Možná se jen něco nezapsalo. Jestli ne, ${EAT_MORE[eatMore] ?? EAT_MORE.unsure}.`;

/** A day or two are more likely holes in the diary. `isSaid` says that `missingWords` are on the screen already. */
function littleWords({ low, too_little: isTooLittle, eat_more: eatMore }, isSaid) {
  // It also counts days that are not in `low`, so a small number would mislead.
  if (isTooLittle) return `${low < 3 ? 'V\u00a0týdnu je' : plural(low, 'den má', 'dny mají', 'dní má')} zapsaného hodně málo jídla.${isSaid ? '' : ` ${missingWords(eatMore)}`}`;
  return `${plural(low, 'den má', 'dny mají', 'dní má')} zapsáno málo jídla, možná v\u00a0${low === 1 ? 'něm' : 'nich'} něco chybí.`;
}

/** Is some of the food of that week likely missing? */
const isThin = ({ low, too_little: isTooLittle }) => low > 0 || isTooLittle === true;

function toTry({ complete, fat, energy, swap, fat_sources: [source] }, isLowest) {
  if (swap) return `${toMeal(swap.meal)} třeba ${named(swap.to.title)} (${grams(swap.to.fat)} tuku) místo jídla ${named(swap.from.title)} (${grams(swap.from.fat)}). Obojí už v\u00a0jídelníčku máš.`;
  if (fat && (fat.days < complete || fat.partly_over > 0) && source) {
    // Written as without fat, but its other values do not agree with that.
    if (source.fat === 0 && !source.incomplete) return `Nejvíc tuku mohlo být v\u00a0jídle ${named(source.title)}, možná až ${grams(source.fat_high)}. Zkontroluj jeho hodnoty podle obalu.`;
    return `Nejvíc tuku přineslo jídlo ${named(source.title)}, ${eatenFat(source, source.incomplete)}. Zkus menší porci nebo lehčí úpravu.`;
  }
  if (isLosing() && energy && energy.days < complete && !(isLowest && energy.average - energy.target < NEAR_LOWEST)) return `Energie byla v\u00a0průměru ${kcal(energy.average)} na den, cíl je ${kcal(energy.target)}.`;
  return null;
}

function weightLine({ weight }) {
  if (!isLosing() || !weight) return null;
  const { trend, per_week: change } = weight;
  const moved = change === null ? '' : Math.abs(change) < 0.05 ? ', skoro beze změny' : `, za týden o\u00a0${kilograms(Math.abs(change))} ${change < 0 ? 'míň' : 'víc'}`;
  return `Váha po vyhlazení ${kilograms(trend)}${moved}.`;
}

/**
 * Null when nothing was written that week. `isLittle` says that the last days
 * have too little food: then no day is praised, neither for its fat nor for
 * being written, and nothing lighter is advised; with `isSaid` the balance
 * over it says the advice for both. `isLowest` says that the target
 * of energy cannot go lower and the weight does not either.
 */
export function weekSummary(summary, { onDiet, isLittle, isSaid, isLowest }) {
  if (!summary || summary.written === 0) return null;
  const { from, to, enough, complete, written } = summary;
  const isUnsure = isLittle || isThin(summary);
  // Nothing lighter is advised after too little food.
  const advice = isThin(summary) ? littleWords(summary, isSaid) : !isLittle && toTry(summary, isLowest);
  const weight = weightLine(summary);
  return h('section', { class: 'week' },
    h('div', { class: 'heading' }, h('h2', {}, 'Ohlédnutí za minulým týdnem'), h('span', { class: 'hint' }, periodOfWeek(from, to))),
    enough ? [
      isUnsure ? h('p', {}, `${writtenDays(written)}, z\u00a0toho celých ${complete}.`)
        : h('div', {}, h('h3', {}, 'Povedlo se'), wentWell(summary, onDiet).map((text) => h('p', {}, text))),
      advice && h('div', {}, !isUnsure && h('h3', {}, 'Zkus příště'), h('p', {}, advice)),
    ] : h('p', { class: 'hint' }, `${complete === 0 ? 'Žádný den není zapsaný celý' : `Celé zapsané ${complete === 1 ? 'je' : 'jsou'} jen ${plural(complete, 'den', 'dny', 'dní')}`}, takže se toho nedá moc říct.`),
    weight && h('p', { class: 'hint' }, weight));
}
