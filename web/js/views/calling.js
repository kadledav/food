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
import { STRONGEST } from '../troubles.js';

const ONE = 'Stačí jedno z\u00a0toho:';
const AMBULANCE = ['náhlá prudká bolest', 'bolest do zad se zvracením', 'horečka nebo zimnice', 'žloutne ti kůže nebo oči'];
const DOCTOR = 'Hned k\u00a0lékaři nebo na pohotovost';
const SOON = ['bolest déle než půl hodiny', 'bolest se zvracením', 'neudržíš ani vodu', 'tmavá moč a\u00a0světlá stolice'];

const DAY_MS = 24 * 3_600_000;
/** What came longer ago, on a day more than seven days back, is a record of the past, also when it is written only now. */
const PAST_MS = 8 * DAY_MS;
/** When nobody knows when it was written, only when it came. */
const UNKNOWN_MS = 3 * DAY_MS;

const list = (reasons) => h('ul', {}, reasons.map((reason) => h('li', {}, reason)));
const call = (number, look) => h('a', { class: `button ${look}`, href: `tel:${number}` }, number);

/**
 * Is it a strong trouble that somebody has written in the last day? It may have
 * begun before: the longest pain is no reason to be silent. `came` is in ms,
 * `written` in seconds as the server has it, null when it does not know.
 */
export const isUrgent = ({ strength, came, written }) => strength === STRONGEST && !(Date.now() - came > PAST_MS)
  && !(written == null ? Date.now() - came >= UNKNOWN_MS : Date.now() - written * 1000 >= DAY_MS);

/** What to do and why at such a trouble, or null. Somebody in pain reads it: a line for each reason. */
export const whenToCall = (trouble) => (isUrgent(trouble) ? h('div', { class: 'calling' },
  h('p', { class: 'calling-whom' }, h('strong', {}, 'Nečekej a\u00a0volej'), ' ', call(155, 'primary'), ' ', h('span', {}, 'nebo ', call(112, 'other'))),
  h('p', {}, ONE),
  list(AMBULANCE),
  h('p', { class: 'calling-whom' }, h('strong', {}, DOCTOR)),
  h('p', {}, ONE),
  list(SOON)) : null);

/** Tells it also who cannot see that it has just appeared. */
export function sayWhenToCall(trouble) {
  if (isUrgent(trouble)) announce(`Nečekej a\u00a0volej 155 nebo 112. ${ONE} ${AMBULANCE.join(', ')}. ${DOCTOR}. ${ONE} ${SOON.join(', ')}.`);
}

/** Brings the box in `screen` where it can be read, when there is one: whole, or from its first word when it is longer than the screen. */
export function showWhenToCall(screen) {
  const box = screen.querySelector('.calling');
  if (!box) return;
  box.scrollIntoView({ block: 'nearest' });
  if (box.getBoundingClientRect().height > innerHeight / 2) box.scrollIntoView({ block: 'start' });
}
