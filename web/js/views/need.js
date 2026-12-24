// How much energy the person really needs, by the diary and the weight. A new
// target is only proposed, and nothing changes without a yes.

import * as api from '../api.js';
import { h, notice } from '../dom.js';
import { kcal, number, plural, shortDay } from '../format.js';
import { acceptEnergy } from '../person.js';

/** What held the proposal. */
const BOUNDS = {
  floor: 'Níž návrh nejde, bylo by to málo.',
  resting: 'Níž návrh nejde, tolik potřebuje tělo i v\u00a0klidu.',
  underweight: 'Váha je na spodní hranici zdravého rozmezí, proto se neubírá.',
  under_healthy: 'Váha je pod zdravým rozmezím, proto se nic neubírá. Nejlíp ti s tím poradí lékař.',
};

const weightWent = (change) => (Math.abs(change) < 0.05 ? 'váha se skoro neměnila'
  : `váha ${change < 0 ? 'ubývala' : 'přibývala'} asi o\u00a0${number(Math.abs(change))}\u00a0kg týdně`);

/** The proposal with both answers, null when there is none. `settled` is called after one, also after a failed try. */
export function needProposal({ proposal, data } = {}, settled) {
  if (!proposal) return null;
  const { kcal: next, present, need, eaten, per_week: change, bound } = proposal;
  const answer = (work, said) => async () => {
    try {
      await work();
      notice(said);
    } finally {
      await settled();
    }
  };
  return h('section', { class: 'proposal' },
    h('h2', {}, 'Návrh: jiný cíl energie'),
    h('p', {}, h('strong', {}, `${kcal(next)} na den`), `, teď je to ${kcal(present)}.`),
    h('p', {}, `Za ${plural(data.days, 'den', 'dny', 'dní')} je zapsáno v\u00a0průměru ${kcal(eaten)} na den a\u00a0${weightWent(change)}. Podle toho potřebuješ asi ${kcal(need)}, aby váha zůstala stejná.`),
    BOUNDS[bound] && h('p', {}, BOUNDS[bound]),
    h('div', { class: 'actions' },
      h('button', { type: 'button', onclick: answer(() => acceptEnergy(next), `Cíl je teď ${kcal(next)} na den.`) }, 'Použít'),
      h('button', { type: 'button', class: 'link', onclick: answer(api.refuseEnergy, 'Cíl zůstává.') }, 'Teď ne')),
    h('p', { class: 'hint' }, 'Vrátit se to dá v\u00a0Nastavení, Cíl.'));
}

/** Why there is no proposal. Not said without a goal: then nobody waits for one. */
const REASONS = {
  few_data: (_, { days, complete, weights, needed }) => `Zatím to nejde poznat. Potřeba je aspoň ${needed.days} dní, z\u00a0toho ${needed.complete} zapsaných celých, a\u00a0${needed.weights} vážení. Teď: ${plural(days, 'den', 'dny', 'dní')}, celých ${complete}, vážení ${weights}.`,
  unclear: () => 'Váha teď hodně kolísá, takže to z\u00a0ní nejde poznat.',
  fits: () => 'Podle zápisů a\u00a0váhy ano.',
  not_less: ({ message }) => message,
  waiting: ({ until }) => `Teď se čeká, co udělá poslední rozhodnutí. Znovu se to ukáže ${until ? `po ${shortDay(until).replaceAll(' ', '\u00a0')}` : 'za pár týdnů'}.`,
};

/** One quiet sentence about the present target, null when there is nothing to say. */
export function needWords({ proposal, reason, data } = {}) {
  const words = !proposal && REASONS[reason?.code];
  return words ? h('section', {}, h('h2', {}, 'Sedí cíl energie?'), h('p', { class: 'hint' }, words(reason, data))) : null;
}
