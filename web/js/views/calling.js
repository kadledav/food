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

import { remember, remembered } from '../device.js';
import { announce, h } from '../dom.js';
import { queue } from '../queue.js';
import { JUST_NOW, STRONGEST } from '../troubles.js';

const ONE = 'když máš aspoň jedno z\u00a0toho:';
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

/** What to do and why. Somebody in pain reads it: a line for each reason. */
export const wholeCall = () => h('div', { class: 'calling' },
  h('p', { class: 'calling-whom' }, h('strong', {}, 'Nečekej a\u00a0volej'), ' ', call(155, 'primary'), ' ', h('span', {}, 'nebo ', call(112, 'other'), ',')),
  h('p', {}, ONE),
  list(AMBULANCE),
  h('p', { class: 'calling-whom' }, h('strong', {}, `${DOCTOR},`)),
  h('p', {}, ONE),
  list(SOON));
/** The same at such a trouble, else null. */
export const whenToCall = (trouble) => (isUrgent(trouble) ? wholeCall() : null);

/** When this phone has shown it on a day the last time, in ms; null after a strong trouble was said again. */
const SEEN = 'calling';
/** The server says only the second in which something was written. */
const SECOND_MS = 1000;
/** Was it on a day already, also as what the person has just said and waits here? */
function isSeen({ came, written }) {
  const at = remembered(SEEN);
  // A clock that was moved back must not hide a new one.
  if (at === null || at > Date.now() + SECOND_MS) return false;
  return written === JUST_NOW || (written == null ? came : written * 1000 + SECOND_MS) <= at;
}
/** From now on the days have only one line about what they have shown, until it is said again. */
export const noteSeen = () => remember(SEEN, Date.now());
// What waited here has got to the server only now, but it is nothing new.
queue.addEventListener('sent', ({ detail: { job } }) => { if (['mark', 'trouble'].includes(job.kind) && remembered(SEEN) !== null) remember(SEEN, Date.now() + SECOND_MS); });

/** Of these troubles of a day: `whole` until it was seen there, then `folded`; null when there is nothing to say. */
export function callingState(troubles) {
  const urgent = troubles.filter(isUrgent);
  return urgent.length === 0 ? null : urgent.every(isSeen) ? 'folded' : 'whole';
}

/** The same in one line, which still says whom to call; `open` shows why. */
export const foldedCall = (open) => h('div', { class: 'calling folded' },
  h('p', { class: 'calling-whom' }, h('strong', {}, 'Nečekej a\u00a0volej'), ' ', h('span', {}, call(155, 'link'), 'nebo ', call(112, 'link'))),
  h('button', { type: 'button', class: 'link', 'aria-expanded': 'false', 'aria-label': 'Kdy volat 155 nebo 112', 'data-focus': 'calling', onclick: open }, 'Kdy?'));

/** Tells it also who cannot see that it has just appeared. Who says it again is told all of it again on the day too. */
export function sayWhenToCall(trouble) {
  if (!isUrgent(trouble)) return;
  remember(SEEN, null);
  announce(`Nečekej a\u00a0volej 155 nebo 112, ${ONE} ${AMBULANCE.join(', ')}. ${DOCTOR}, ${ONE} ${SOON.join(', ')}.`);
}

/** Brings the box in `screen` where it can be read, when there is one: whole, or from its first word when it is longer than the screen. */
export function showWhenToCall(screen) {
  const box = screen.querySelector('.calling');
  if (!box) return;
  box.scrollIntoView({ block: 'nearest' });
  if (box.getBoundingClientRect().height > innerHeight / 2) box.scrollIntoView({ block: 'start' });
}
