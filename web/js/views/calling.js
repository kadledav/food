// When not to wait and call for help. Always the same words at a strong
// trouble: the app judges nothing, so it neither frightens nor calms down.
//
// What to do is from public institutions, read on 24 December 2026:
// - NHS, nhs.uk, "Symptoms of gallstones" - ambulance or emergency department:
//   sudden severe pain in the tummy, pain that spreads to the back while being
//   sick, a very high temperature or shivering, yellow skin or eyes; one of them
//   is enough. Pain over 30 minutes: a doctor urgently.
// - NHS, "Diarrhoea and vomiting" - urgently: being sick and unable to keep fluid
//   down. "Jaundice" - urgently, also with dark urine and pale stools.
// - NIDDK, niddk.nih.gov, "Symptoms & Causes of Gallstones" - a doctor right
//   away: pain for several hours, vomiting, even a low fever, chills, jaundice,
//   tea-colored urine and light-colored stools.
// Where they differ, the stricter one holds.
// - The Czech numbers: 155 ambulance, 112 any emergency (portal.gov.cz).

import { announce, h } from '../dom.js';
import { STRENGTHS } from '../troubles.js';

const STRONGEST = STRENGTHS.at(-1)[0];

const ONE = 'Stačí jedno z\u00a0toho:';
const AMBULANCE = ['náhlá prudká bolest', 'bolest do zad se zvracením', 'horečka nebo zimnice', 'žloutne ti kůže nebo oči'];
const DOCTOR = 'Hned k\u00a0lékaři nebo na pohotovost';
const SOON = ['bolest déle než půl hodiny', 'zvracíš a\u00a0neudržíš ani vodu', 'tmavá moč a\u00a0světlá stolice'];

/** For so long it is help, later only a record. */
const DAY_MS = 24 * 3_600_000;

const list = (reasons) => h('ul', {}, reasons.map((reason) => h('li', {}, reason)));
const call = (number, look) => h('a', { class: `button ${look}`, href: `tel:${number}` }, number);

/** Is it a strong trouble of the last day? `came` is in ms; what has no time yet may be happening now. */
export const isUrgent = (strength, came) => strength === STRONGEST && !(Date.now() - came >= DAY_MS);

/** What to do and why at such a trouble, or null. Somebody in pain reads it: a line for each reason. */
export const whenToCall = (strength, came) => (isUrgent(strength, came) ? h('div', { class: 'calling' },
  h('p', { class: 'calling-whom' }, h('strong', {}, 'Nečekej a\u00a0volej'), ' ', call(155, 'primary'), ' ', h('span', {}, 'nebo ', call(112, 'other'))),
  h('p', {}, ONE),
  list(AMBULANCE),
  h('p', { class: 'calling-whom' }, h('strong', {}, DOCTOR)),
  h('p', {}, ONE),
  list(SOON)) : null);

/** Tells it also who cannot see that it has just appeared. */
export function sayWhenToCall(strength, came) {
  if (isUrgent(strength, came)) announce(`Nečekej a\u00a0volej 155 nebo 112. ${ONE} ${AMBULANCE.join(', ')}. ${DOCTOR}. ${ONE} ${SOON.join(', ')}.`);
}
