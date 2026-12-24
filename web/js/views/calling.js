// When not to wait and call for help. Always the same words at a strong
// trouble: the app judges nothing, so it neither frightens nor calms down.
//
// What to do is from public institutions, read on 24 December 2026:
// - NHS, nhs.uk, "Symptoms of gallstones" - ambulance or emergency department:
//   sudden severe pain in the tummy, pain that spreads to the back while being
//   sick, a very high temperature or shivering, yellow skin or eyes; do not
//   drive yourself. Pain over 30 minutes: a doctor urgently.
// - NIDDK, niddk.nih.gov, "Symptoms & Causes of Gallstones" - a doctor right
//   away: pain for several hours, vomiting, even a low fever, chills, jaundice.
// - The Czech numbers: 155 ambulance, 112 any emergency (hzscr.gov.cz).

import { announce, h } from '../dom.js';
import { STRENGTHS } from '../troubles.js';

const STRONGEST = STRENGTHS.at(-1)[0];

const call = (number) => h('a', { class: 'call', href: `tel:${number}` }, number);

/** The sentence for this strength of a trouble, or null. */
export const whenToCall = (strength) => (strength === STRONGEST ? h('p', { class: 'calling' },
  'Nečekej a\u00a0volej ', call(155), ' nebo ', call(112), ', když je bolest náhlá a\u00a0prudká, jde do zad a\u00a0zvracíš, máš horečku nebo zimnici, nebo ti žloutne kůže či oči. ',
  'Když bolest trvá déle než půl hodiny, zavolej hned lékaři nebo se nech odvézt na pohotovost.') : null);

/** Tells it also who cannot see that it has just appeared. */
export function sayWhenToCall(strength) {
  const words = whenToCall(strength);
  if (words) announce(words.textContent);
}
