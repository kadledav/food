// What was written or thrown away by one tap a moment ago, so that it can be
// taken back, or the portion of a meal changed, where it was tapped. Only the
// last one: a way back must never lead to something older than what was done since.

import * as diary from './diary.js';
import { resize } from './eating.js';
import * as queued from './queue.js';
import { Changed } from './saved.js';
import { removeTrouble, TROUBLE } from './troubles.js';

/**
 * {key, title, date, isMeal, weighs, factor, entry, trouble, restore}: `weighs` is
 * what a portion of a pot weighs, null when nobody knows, undefined for what is from no pot, `entry` or `trouble`
 * once the server has confirmed it, `restore` brings back what it was made from.
 * With `thrown` nothing was written, and that is all.
 */
let last = null;

/**
 * {title, date, factor, entry, isMeal, weighs, thrown, waits}, null when there is nothing to take back:
 * also when the server refused it, then its row on the day says why.
 */
export function lastWritten() {
  if (!last) return null;
  if (last.thrown) return { ...last, waits: false };
  const job = queued.unsent('again', 'trouble').find(({ key }) => key === last.key);
  const sent = last.entry ?? last.trouble;
  if (!sent && (!job || job.state === 'refused')) return null;
  return { ...last, factor: last.factor ?? last.entry?.portion ?? null, waits: !sent && job.problem !== null };
}
export const forgetWritten = () => { last = null; };
/** `restore` puts back what was thrown away. */
export const noteThrown = ({ title, date, restore }) => {
  last = { key: null, title, date, isMeal: false, factor: null, entry: null, restore, thrown: true };
};

/** {key, id, isNoted, codes} of the last meal given to the model: `id` of its entry once the server has it, `codes` of products in its photo. */
let captured = null;
const isCaptured = ({ key = null, id = null }) => captured !== null && (captured.key === key || (id !== null && captured.id === id));
export const isJustCaptured = (id) => captured !== null && captured.id === id;
/** Has the person added a note to it since? */
export const isNotedSince = (id) => isJustCaptured(id) && captured.isNoted;
/** `about` is {key, id} of a meal with a new note. */
export const noteAdded = (about) => { if (isCaptured(about)) captured.isNoted = true; };
/** {key, id, codes} of the meal `about` {key, id} when it may be a product instead, else null. */
export const productIn = (about) => (isCaptured(about) && captured.codes.length > 0 ? { ...captured } : null);
export const forgetCaptured = () => { captured = null; };

/**
 * `source` and `totals` are as in `repertoire`, `flags` what the person said
 * about it now, `factor`, `food` and `weighs` as `helpingOf` gives them, `job` what it
 * was in the queue before, `unknown` says that something in it is in no sum; `restore` is called when it is taken back. Resolves to false when the phone could not store it.
 */
export async function writeAgain({ source, title, totals, flags, factor = null, food = null, unknown = false, weighs, moment }, job = null, restore = null) {
  const { key, safe } = await queued.send({
    kind: 'again', source, title, totals, factor, food, flags, unknown, moment,
    // What was tried before was only looking it up.
    tried: false, others: diary.knownEntries(moment.date),
  }, job);
  last = { key, title, date: moment.date, time: moment.time, isMeal: true, weighs, factor, entry: null, restore };
  return safe;
}

/** A trouble without a meal; `about` is {strength, note}, `job` as in `writeAgain`. Resolves as that. */
export async function writeTrouble(about, moment, job = null) {
  const { key, safe } = await queued.send({ kind: 'trouble', title: TROUBLE, about, moment, problem: null, code: null, tried: false }, job);
  last = { key, title: TROUBLE, date: moment.date, time: moment.time, isMeal: false, factor: null, entry: null };
  return safe;
}

queued.queue.addEventListener('handed', ({ detail: { job } }) => {
  if (queued.MEAL_JOBS.includes(job.kind)) captured = job.kind === 'meal' ? { key: job.key, id: null, isNoted: false, codes: job.codes ?? [] } : null;
  if ([...queued.MEAL_JOBS, 'trouble'].includes(job.kind)) forgetWritten();
});
queued.queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.key === captured?.key) captured.id = result.id;
  if (job.key === last?.key) last = { ...last, [job.kind === 'trouble' ? 'trouble' : 'entry']: result };
});

/** Is `which`, as from `lastWritten`, still the last one? What was thrown away has no key. */
const isLast = ({ key, restore }) => last !== null && last.key === key && (key !== null || last.restore === restore);
/** What is known now about `which`: a tap is about the one that was drawn, though something else may have been written since. */
const known = (which) => (isLast(which) ? last : { ...which, entry: which.entry ?? diary.knownEntry(queued.entryOf(which.key)) });

/** `which` is as from `lastWritten`. */
export async function takeBack(which) {
  const { key, title, date, time, isMeal, entry, trouble, restore, thrown } = known(which);
  if (isLast(which)) last = null;
  // First, so that the phone cannot lose it in between.
  await restore?.();
  if (thrown) return;
  if (entry) await queued.takeBack({ id: entry.id }, { kind: 'again', title, moment: { date, time: entry.time } });
  else if (trouble) await removeTrouble(trouble);
  else await queued.unmake(key, { kind: isMeal ? 'again' : 'trouble', title, moment: { date, time } });
}

/** `which` is as from `lastWritten`. Resolves to false when it is just being sent. */
export async function setPortion(which, factor) {
  const note = (changes) => { if (isLast(which)) last = { ...last, ...changes }; };
  const { key, entry } = known(which);
  if (entry) {
    const resized = await diary.change(() => resize(entry, factor)).catch((problem) => {
      if (problem instanceof Changed) note({ entry: problem.stored });
      throw problem;
    });
    note({ entry: resized });
  } else if (!await queued.amend(key, { factor })) return false;
  note({ factor });
  return true;
}
