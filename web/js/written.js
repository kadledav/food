// What was written by one tap a moment ago, a meal or a trouble, so that it can
// be taken back, or the portion of a meal changed, where it was tapped.

import * as diary from './diary.js';
import { resize } from './eating.js';
import * as queued from './queue.js';
import { Changed } from './saved.js';
import { removeTrouble, TROUBLE } from './troubles.js';

/**
 * {key, title, date, isMeal, factor, entry, trouble, restore}: `entry` or `trouble`
 * once the server has confirmed it, `restore` brings back what it was made from.
 */
let last = null;

/**
 * {title, date, factor, entry, isMeal, waits}, null when there is nothing to take back:
 * also when the server refused it, then its row on the day says why.
 */
export function lastWritten() {
  if (!last) return null;
  const job = queued.unsent('again', 'trouble').find(({ key }) => key === last.key);
  const sent = last.entry ?? last.trouble;
  if (!sent && (!job || job.state === 'refused')) return null;
  return { ...last, factor: last.factor ?? last.entry?.portion ?? null, waits: !sent && job.problem !== null };
}
export const forgetWritten = () => { last = null; };

/**
 * `source` and `totals` are as in `repertoire`, `flags` what the person said
 * about it now, `job` what it was in the queue before; `restore` is called when
 * it is taken back. Resolves to false when the phone could not store it.
 */
export async function writeAgain({ source, title, totals, flags, moment }, job = null, restore = null) {
  const { key, safe } = await queued.send({
    kind: 'again', source, title, totals, factor: null, food: null, flags, moment,
    // What was tried before was only looking it up.
    tried: false, others: diary.knownEntries(moment.date),
  }, job);
  last = { key, title, date: moment.date, isMeal: true, factor: null, entry: null, restore };
  return safe;
}

/** A trouble without a meal; `about` is {strength, note}, `job` as in `writeAgain`. Resolves as that. */
export async function writeTrouble(about, moment, job = null) {
  const { key, safe } = await queued.send({ kind: 'trouble', title: TROUBLE, about, moment, problem: null, code: null, tried: false }, job);
  last = { key, title: TROUBLE, date: moment.date, isMeal: false, factor: null, entry: null };
  return safe;
}

queued.queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.key === last?.key) last = { ...last, [job.kind === 'trouble' ? 'trouble' : 'entry']: result };
});

export async function takeBack() {
  const { key, title, date, entry, trouble, restore } = last;
  last = null;
  // First, so that the phone cannot lose it in between.
  await restore?.();
  if (entry) await queued.takeBack({ id: entry.id }, { kind: 'again', title, moment: { date, time: entry.time } });
  else if (trouble) await removeTrouble(trouble);
  else await queued.discard(key);
}

/** Resolves to false when it is just being sent. */
export async function setPortion(factor) {
  const { key, entry } = last;
  if (entry) {
    const resized = await diary.change(() => resize(entry, factor)).catch((problem) => {
      if (problem instanceof Changed) last = { ...last, entry: problem.stored };
      throw problem;
    });
    last = { ...last, entry: resized };
  } else if (!await queued.amend(key, { factor })) return false;
  last = { ...last, factor };
  return true;
}
