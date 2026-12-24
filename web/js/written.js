// The meal written by one tap a moment ago, so that it can be taken back or
// its portion changed where it was tapped.

import * as diary from './diary.js';
import { resize } from './eating.js';
import * as queued from './queue.js';
import { Changed } from './saved.js';

/** {key, title, date, factor, entry}: `entry` once the server has confirmed it. */
let last = null;

/**
 * {title, date, factor, entry, waits}, null when there is nothing to take back:
 * also when the server refused it, then its row on the day says why.
 */
export function lastWritten() {
  if (!last) return null;
  const job = queued.unsent('again').find(({ key }) => key === last.key);
  if (!last.entry && (!job || job.state === 'refused')) return null;
  return { ...last, factor: last.factor ?? last.entry?.portion ?? null, waits: !last.entry && job.problem !== null };
}
export const forgetWritten = () => { last = null; };

/** `source` and `totals` are as in `repertoire`. Resolves to false when the phone could not store it. */
export async function writeAgain({ source, title, totals, moment }) {
  const { key, safe } = await queued.send({ kind: 'again', source, title, totals, factor: null, moment });
  last = { key, title, date: moment.date, factor: null, entry: null };
  return safe;
}

queued.queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.key === last?.key) last = { ...last, entry: result };
});

export async function takeBack() {
  const { key, title, date, entry } = last;
  last = null;
  if (entry) await queued.takeBack({ id: entry.id }, { kind: 'again', title, moment: { date, time: entry.time } });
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
