// Oil, butter or a dressing that the person adds to a meal, over the estimate.
// What waits in this phone counts at once; the verdict only the server says.

import { fatItem } from './fat-item.js';
import * as queued from './queue.js';
import { withItems } from './reckoning.js';

/** [grams of a whole portion, name for people] */
export const SPOONS = [[5, 'Lžička'], [10, 'Lžíce']];
/** The server takes no more of it in one portion. */
export const MOST_GRAMS = 100;

const jobOf = ({ id }) => queued.unsent('fat').find(({ entry }) => entry.id === id);
const gramsOf = (entry) => entry.added_fat?.grams ?? null;

/** The entry with the fat as the person left it. */
export function withFat(entry) {
  const job = jobOf(entry);
  if (!job || job.state === 'refused' || job.grams === gramsOf(entry)) return entry;
  const others = entry.items.filter(({ added }) => !added);
  const after = job.grams === null ? null : fatItem(job.grams, entry.portion);
  return { ...withItems(entry, after ? [...others, after] : others), added_fat: after && { position: others.length, grams: job.grams } };
}

/** May the server still get a change of it from this phone? */
export const isFatUnsent = (entry) => jobOf(entry) !== undefined;

/** What the person should know about its way to the server: {key, state, problem}, or null. */
export function fatOnWay(entry) {
  const job = jobOf(entry);
  return job && (job.problem || job.slow) ? { key: job.key, state: job.state, problem: job.problem } : null;
}

/** Did the server refuse more fat than the entry has, so that at least that much is in no sum? */
export function lacksFat(entry) {
  const job = jobOf(entry);
  return job?.state === 'refused' && job.grams > (gramsOf(entry) ?? 0);
}

/** One line for the day about it, or null. */
export function fatWords(entry) {
  const way = fatOnWay(entry);
  if (!way) return null;
  return way.state === 'refused' ? 'Tuk navíc se nepřidal, otevři jídlo' : 'Tuk navíc čeká na odeslání';
}

/**
 * So much of it in a whole portion instead of what was there, null takes it
 * back. `entry` is as the server has it. Resolves to false when the phone could
 * not store it.
 */
export async function setFat(entry, grams) {
  const job = jobOf(entry);
  if (!job) return (await queued.send({ kind: 'fat', entry: { id: entry.id }, grams })).safe;
  // What has never left the phone needs no taking back.
  if (!job.tried && grams === gramsOf(entry)) {
    await queued.discard(job.key);
    return true;
  }
  return queued.revise(job.key, { grams });
}
