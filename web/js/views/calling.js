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
// - The Czech numbers: 155 ambulance, 112 any emergency (portal.gov.cz).

import { announce, h } from '../dom.js';
import { STRENGTHS } from '../troubles.js';

const STRONGEST = STRENGTHS.at(-1)[0];

const REASONS = ['náhlá prudká bolest', 'bolest do zad se zvracením', 'horečka nebo zimnice', 'žloutne ti kůže nebo oči'];
const LATER = 'Bolest déle než půl hodiny: hned k\u00a0lékaři nebo na pohotovost.';

/** For so long it is help, later only a record. */
const DAY_MS = 24 * 3_600_000;

const call = (number, look) => h('a', { class: `button ${look}`, href: `tel:${number}` }, number);

/** Is it a strong trouble of the last day? `came` is in ms; what has no time yet may be happening now. */
export const isUrgent = (strength, came) => strength === STRONGEST && !(Date.now() - came >= DAY_MS);

/** What to do and why at such a trouble, or null. Somebody in pain reads it: a line for each reason. */
export const whenToCall = (strength, came) => (isUrgent(strength, came) ? h('div', { class: 'calling' },
  h('p', { class: 'calling-whom' }, h('strong', {}, 'Nečekej a\u00a0volej'), ' ', call(155, 'primary'), ' ', h('span', {}, 'nebo ', call(112, 'other'))),
  h('ul', {}, REASONS.map((reason) => h('li', {}, reason))),
  h('p', {}, LATER)) : null);

/** Tells it also who cannot see that it has just appeared. */
export function sayWhenToCall(strength, came) {
  if (isUrgent(strength, came)) announce(`Nečekej a\u00a0volej 155 nebo 112: ${REASONS.join(', ')}. ${LATER}`);
}
