// Wording of energy for who is losing weight. It is always the second thing
// after the fat, and more than the target is never a fault.

import { h } from './dom.js';
import { kcal, outOf } from './format.js';
import { isLosing } from './person.js';

/** What is left of the target, or how much is over it. `bound` as with the fat. */
function balance({ target, eaten, left, missing }) {
  const over = eaten > target;
  return { over, text: kcal(over ? eaten - target : left), bound: missing > 0 ? (over ? 'nejméně ' : 'nejvýš ') : '' };
}

/** The energy of a day when it is to be watched, else null. */
export const watched = (day) => (isLosing() ? day?.energy ?? null : null);

/** One line under the fat of the day. */
export function energyLine(energy, when) {
  const { over, text, bound } = balance(energy);
  if (over) return h('p', { class: 'left-energy' }, `Energie ${bound}o `, h('strong', {}, text), ' nad cíl');
  return h('p', { class: 'left-energy' }, `${when.past ? 'Zbývalo' : 'Zbývá'} ${bound}`, h('strong', {}, text), ` ${outOf(kcal(energy.target).replace(/\D+$/, ''))}`);
}

/** What a meal means for the energy, in one sentence; `energy` is of the day with it, `isPartly` says that something in it is in no sum. */
export function energyEffect(totals, energy, { eaten = false, today = true, isPartly = false } = {}) {
  const { over, text, bound } = balance(energy);
  const day = today ? 'dnes' : 'ten den';
  const rest = over ? `${eaten ? day : `pak ${today ? 'budeš dnes' : 'to ten den je'}`} ${bound}o\u00a0${text} nad cílem`
    : `${eaten ? '' : 'pak '}${day} ${eaten ? (today ? 'zbývá' : 'zbývalo') : 'zbude'} ${bound}${text}`;
  return h('p', { class: 'energy-effect' }, `${isPartly ? 'nejméně ' : ''}${kcal(totals.kcal)}, ${rest}.`);
}
