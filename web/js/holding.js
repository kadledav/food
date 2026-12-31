// What the server says about the rest of a day, a verdict, what is left or what
// still fits, is true only for a moment. This is the one place that says how
// long it holds, so that no screen shows an old one as if it did.

import { lacksFat } from './added-fat.js';
import * as diary from './diary.js';
import { momentOf, now, said } from './format.js';
import * as person from './person.js';
import { MEAL_JOBS, onItsWay, queue, unsent, unsettled } from './queue.js';
import { bounded } from './reckoning.js';
import { kindAt } from './when.js';

/** Another phone may have written something since. */
const HOLDS_MS = 60_000;
const LOOK_MS = 1000;

/** On which day a job changes what was eaten; null when it does not, undefined when nobody here knows which one. */
function changedDay({ kind, moment, entry, what }) {
  if (MEAL_JOBS.includes(kind)) return moment.date;
  if (['correct', 'fat', 'note'].includes(kind)) return diary.knownEntry(entry.id)?.date;
  if (!MEAL_JOBS.includes(what.kind)) return null;
  return what.moment?.date ?? (entry ? diary.knownEntry(entry.id)?.date : undefined);
}
/** What waits in this phone and the server cannot count in yet. */
const waitingFor = (date, own = null) => onItsWay(...MEAL_JOBS, 'correct', 'fat', 'note', 'takeback').filter((job) => job.key !== own && [date, undefined].includes(changedDay(job)));

/** Does it wait for more than a moment? */
export const isStuck = (date) => waitingFor(date).some(({ problem, slow }) => problem || slow);

/**
 * Does an answer about the day `date`, asked for at `at`, still hold? `own` is
 * the key of a job that it is about, so that one changes nothing.
 */
export function holds(at, date, own = null) {
  // Both are read each time, so that a clock moved back is noticed at once.
  const changed = Math.max(diary.changedAt(), person.changedAt());
  const age = Date.now() - at;
  return age >= 0 && age <= HOLDS_MS && at >= changed && waitingFor(date, own).length === 0;
}

/** Is there a meal of that day with an added fat that the server refused? */
const fatLacksOn = (date) => unsent('fat').some((job) => changedDay(job) === date && lacksFat(diary.knownEntry(job.entry.id)));

/**
 * What was eaten on the day `date` and the server refused, so no verdict of it
 * knows about it: {what, way} in words, null when there is nothing like that.
 * With `isMeal` a whole meal is missing, and with `isMore` that or a fat added to one, so there was more than any sum says.
 * It waits for the person, so it may take days; other days do not mind.
 */
export function uncountedWords(date, own = null) {
  const meals = unsettled(date, own).length;
  if (meals > 1) return { what: 'Nepočítají se jídla, která server odmítl.', way: 'Vyřeš je v\u00a0deníku.', isMeal: true, isMore: true };
  if (meals === 1) return { what: 'Nepočítá se jídlo, které server odmítl.', way: 'Vyřeš ho v\u00a0deníku.', isMeal: true, isMore: true };
  return unsent('correct', 'fat', 'note').some((job) => job.state === 'refused' && changedDay(job) === date) ? { what: 'Nepočítá se změna jídla, kterou server odmítl.', way: 'Vyřeš ji v\u00a0deníku.', isMore: fatLacksOn(date) } : null;
}

/**
 * Does the server not know all that was eaten at `meal` of the day `date`: was
 * something refused, or does it wait here? `own` as above, `id` is the entry
 * that it is asked for, whose own changes are said at it.
 */
export function isUncountedAt(date, meal, { own = null, id = null } = {}) {
  const jobs = [...unsettled(date, own), ...unsent(...MEAL_JOBS, 'correct', 'fat', 'note').filter((job) => job.key !== own && changedDay(job) === date)];
  return jobs.some(({ entry, moment }) => (entry ? entry.id !== id && diary.knownEntry(entry.id)?.meal === meal
    : (moment?.meal || kindAt(moment?.time || now().time)) === meal));
}

/** `part`, a day or an answer about the day `date`, with the refused meals and added fat of that day: more is not left than its `diet` and `energy` say. */
export const withUncounted = (part, date, own = null) => bounded(part, unsettled(date, own).length + (fatLacksOn(date) ? 1 : 0));

/** What to say instead of a judgement; `at` is when the last one was asked for, undefined without any. */
export function noJudgement({ at, date, offline }) {
  if (offline) {
    return at === undefined || holds(at, date) ? 'Posouzení přijde se signálem.'
      : `Naposledy posouzeno ${said(momentOf(at), now().date)}, od té doby se den mohl změnit. Nové posouzení přijde se signálem.`;
  }
  return isStuck(date) ? 'Posouzení přijde, až se odešle, co čeká v\u00a0telefonu.' : 'Počítám…';
}

/**
 * Watches an answer that is on the screen until `signal` ends: `draw` is called
 * as soon as it stops holding or holds again, and with every change of the
 * queue; `ask` when what waited has got to the server, so that a new one can
 * be had. Otherwise a screen asks from time to time by itself (refresh.js).
 */
export function watchHolding(isHolding, { draw, ask = () => {} }, signal) {
  let held = isHolding();
  const look = () => {
    const before = held;
    held = isHolding();
    if (held !== before) draw();
  };
  const timer = setInterval(look, LOOK_MS);
  signal.addEventListener('abort', () => clearInterval(timer));
  queue.addEventListener('change', () => { held = isHolding(); draw(); }, { signal });
  document.addEventListener('visibilitychange', look, { signal });
  for (const type of ['sent', 'gone']) queue.addEventListener(type, () => { if (!isHolding()) ask(); }, { signal });
}
