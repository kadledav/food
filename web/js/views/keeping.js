// Keeping the weight once it is reached: an offer, and later one word when the
// trend went away from it. Neither comes back after an answer.

import * as api from '../api.js';
import { h, notice } from '../dom.js';
import { kcal, kilograms } from '../format.js';
import { acceptKeeping } from '../person.js';

/** What the energy of a day will be, null when nobody knows it. */
function energyWords({ kcal: next, present }) {
  if (next === null) return null;
  return next === present ? `Cíl energie zůstane ${kcal(next)} na den.` : `Cíl energie bude ${kcal(next)} na den místo ${kcal(present)}.`;
}

const offered = (offer, answer) => h('section', { class: 'proposal' },
  h('h2', {}, 'Cílová váha je tady'),
  h('p', {}, h('strong', {}, kilograms(offer.kg)), 'Můžeš přejít z\u00a0hubnutí nebo přibírání na držení váhy.'),
  h('p', {}, [energyWords(offer), 'Aplikace pak dá jednou vědět, kdyby se trend vzdálil o\u00a0víc než 1,5\u00a0kg.'].filter(Boolean).join(' ')),
  h('div', { class: 'actions' },
    h('button', { type: 'button', onclick: answer(() => acceptKeeping(offer.kg), `Držíš ${kilograms(offer.kg)}.`) }, 'Držet'),
    h('button', { type: 'button', class: 'link', onclick: answer(() => api.refuseKeeping(offer.reached), 'Cíl zůstává, jak je.') }, 'Nechat, jak to je')));

/** The one thing to do, by the word of the server. */
const ADVICE = {
  lose_slowly: 'Jestli se chceš vrátit, nejlíp to jde pomalu: v\u00a0cíli zvol Zhubnout a\u00a00,25\u00a0kg týdně.',
  eat_more: 'Jestli to nebyl záměr, přidej si na den trochu jídla, třeba větší přílohu.',
  doctor: 'Váha je teď pod zdravým rozmezím. Nejlíp ti s\u00a0tím poradí lékař.',
};

const wentAway = ({ by, trend, date, advice }, { kg }, answer) => h('section', { class: 'went-away' },
  h('h2', {}, 'Váha se trochu posunula'),
  h('p', {}, `Trend je teď ${kilograms(trend)}, to je o\u00a0${kilograms(Math.abs(by))} ${by > 0 ? 'víc' : 'míň'} než ${kilograms(kg)}, které držíš.`),
  ADVICE[advice] && h('p', {}, ADVICE[advice]),
  h('div', { class: 'actions' },
    advice === 'lose_slowly' && h('button', { type: 'button', onclick: answer(async () => { await api.keepingTold(date); location.hash = '#/cil'; }) }, 'Otevřít cíl'),
    h('button', { type: 'button', class: advice === 'lose_slowly' && 'link', onclick: answer(() => api.keepingTold(date)) }, 'Rozumím')));

/** What there is to say now, null for nothing. `settled` is called after an answer, also after a failed try. */
export function keepingWords({ offer, kept, away } = {}, settled) {
  const answer = (work, said) => async () => {
    try {
      await work();
      if (said) notice(said);
    } finally {
      await settled();
    }
  };
  if (offer) return offered(offer, answer);
  return away && kept ? wentAway(away, kept, answer) : null;
}
