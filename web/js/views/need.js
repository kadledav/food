// How much energy the person really needs, by the diary and the weight. A new
// target is only proposed, and nothing changes without a yes.

import * as api from '../api.js';
import { h, notice } from '../dom.js';
import { kcal, number, plural, shortDay } from '../format.js';
import { acceptEnergy, fatLimits } from '../person.js';

/**
 * Why the proposed target is not just the need with the pace. By the word of
 * the server, each gets the proposal.
 */
const BOUNDS = {
  step: ({ wanted }) => `Cíl by proto měl být asi ${kcal(wanted)}, najednou se ale mění nejvýš o\u00a0150.`,
  floor: () => 'Níž cíl nejde, bylo by to málo. Hubnutí proto půjde pomaleji než zvolené tempo.',
  resting: () => 'Níž cíl nejde, tolik potřebuje tělo i\u00a0v\u00a0klidu. Hubnutí proto půjde pomaleji než zvolené tempo.',
  too_little: () => 'Níž cíl nejde, bylo by to málo.',
  target_weight: () => 'Cílová váha už je blízko nebo na ní jsi, proto se skoro nic neubírá.',
  underweight: () => 'Váha je na spodní hranici zdravého rozmezí, proto se neubírá.',
  under_healthy: () => 'Váha je pod zdravým rozmezím, proto se nic neubírá. Nejlíp ti s\u00a0tím poradí lékař.',
  minor: () => 'Do osmnácti let aplikace neubírá nic.',
};

/** To who wants to lose, when the lowest target is near the need: that losing is slower would not be true. */
const STILL = 'Níž cíl nejde, jídla by bylo málo. Při současném pohybu se váha nejspíš skoro nezmění, pomůže spíš víc pohybu než míň jídla.';

/** From the need to the target, in one or two sentences; null when they are the same. */
function boundWords(proposal) {
  const { kcal: next, need, bound, still } = proposal;
  if (still) return STILL;
  if (bound !== null) return BOUNDS[bound]?.(proposal) ?? 'Cíl je kvůli dalším pravidlům výpočtu trochu jiný.';
  if (next === need) return null;
  return next < need ? 'Cíl je nižší, aby váha pomalu ubývala.' : 'Cíl je vyšší, aby váha pomalu přibývala.';
}

const weightWent = (change) => (Math.abs(change) < 0.05 ? 'váha se skoro neměnila'
  : `váha ${change < 0 ? 'ubývala' : 'přibývala'} asi o\u00a0${number(Math.abs(change))}\u00a0kg týdně`);

/** The proposal with both answers, null when there is none. `settled` is called after one, also after a failed try. */
export function needProposal({ proposal, data } = {}, settled) {
  if (!proposal) return null;
  const { kcal: next, present, need, eaten, per_week: change } = proposal;
  const answer = (work, said) => async () => {
    try {
      await work();
      notice(said);
    } finally {
      await settled();
    }
  };
  const bound = boundWords(proposal);
  // More energy is no more fat.
  const limits = next > present && fatLimits();
  return h('section', { class: 'proposal' },
    h('h2', {}, 'Návrh: jiný cíl energie'),
    h('p', {}, h('strong', {}, `${kcal(next)} na den`), ` místo ${kcal(present)}`),
    h('p', {}, `Aby váha zůstala stejná, potřebuješ podle zápisů asi ${kcal(need)}.`, bound && ` ${bound}`, limits && ` Limit tuku zůstává ${number(limits.day)}\u00a0g.`),
    h('div', { class: 'actions' },
      h('button', { type: 'button', onclick: answer(() => acceptEnergy(next), `Cíl je teď ${kcal(next)} na den.`) }, 'Použít'),
      h('button', { type: 'button', class: 'link', onclick: answer(api.refuseEnergy, 'Cíl zůstává.') }, 'Teď ne')),
    h('details', {}, h('summary', {}, 'Z\u00a0čeho to vychází'),
      h('p', { class: 'hint' }, `Za ${plural(data.days, 'den', 'dny', 'dní')} je zapsáno v\u00a0průměru ${kcal(eaten)} na den a\u00a0${weightWent(change)}. Vrátit se to dá v\u00a0Nastavení, Cíl.`)));
}

/** Why there is no proposal, by the word of the server: each gets its reason and the data. */
const REASONS = {
  // Nobody waits for a proposal without a goal.
  no_profile: () => null,
  few_data: (_, { days, complete, weights, needed }) => `Zatím to nejde poznat. Potřeba je aspoň ${needed.days} dní, z\u00a0toho ${needed.complete} zapsaných celých, a\u00a0${needed.weights} vážení. Teď: ${plural(days, 'den', 'dny', 'dní')}, celých ${complete}, vážení ${weights}.`,
  not_sure: ({ days }) => `Zatím to nejde říct jistě.${days ? ` Čím déle budeš zapisovat a\u00a0vážit se, tím jistější odpověď bude, nejlepší po osmi týdnech, tedy asi za ${plural(days, 'den', 'dny', 'dní')}.` : ''}`,
  unclear: () => 'Váha hodně kolísá, takže to z\u00a0ní nejde poznat.',
  fits: () => 'Podle zápisů a\u00a0váhy ano.',
  lowest: ({ message }) => message,
  not_less: ({ message }) => message,
  waiting: ({ until }) => `Teď se čeká, co udělá poslední rozhodnutí. Znovu se to ukáže ${until ? `po ${shortDay(until).replaceAll(' ', '\u00a0')}` : 'za pár týdnů'}.`,
};
/** A newer server may have one that this page does not know, but it always says a sentence. */
const otherReason = ({ message }) => message || 'Teď k\u00a0tomu není co říct.';

/** What is written against the target; no fault, only a fact. */
const overWords = ({ eaten, target }) => `Podle zápisů jíš v\u00a0průměru ${kcal(eaten)} na den, cíl je ${kcal(target)}.`;

/** Is the target the lowest one already, while the weight does not get down? */
export const cannotGoLower = (energy) => energy?.reason?.code === 'lowest';

/** One quiet sentence about the present target, null when there is nothing to say. */
export function needWords({ proposal, reason, data } = {}) {
  const words = !proposal && reason && (REASONS[reason.code] ?? otherReason)(reason, data);
  return words ? h('div', {}, h('h3', {}, 'Sedí cíl energie?'),
    h('p', { class: 'hint' }, words), reason.over && h('p', { class: 'hint' }, overWords(reason.over))) : null;
}
