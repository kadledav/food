// Oil, butter or a dressing that the person adds to a meal, over the estimate.
// What waits in this phone counts at once; the verdict only the server says.

import { fatItem } from './fat-item.js';
import { COUNTED, sumOf } from './nutrients.js';
import * as queued from './queue.js';
import { withChanged } from './reckoning.js';

/** [grams of a whole portion, name for people] */
export const SPOONS = [[5, 'Lžička'], [10, 'Lžíce']];
/** The server takes no more of it in one portion. */
export const MOST_GRAMS = 100;

const tenths = (value) => Math.round(value * 10) / 10;
const jobOf = ({ id }) => queued.unsent('fat').find(({ entry }) => entry.id === id);
const gramsOf = (entry) => entry.added_fat?.grams ?? null;

/** The entry as the person left it, without a verdict while that would be about something else. */
export function asLeft(entry) {
  const job = jobOf(entry);
  if (!job || job.state === 'refused' || job.grams === gramsOf(entry)) return entry;
  const others = entry.items.filter(({ added }) => !added);
  const before = entry.items.find(({ added }) => added);
  const after = job.grams === null ? null : fatItem(job.grams, entry.portion);
  const items = after ? [...others, after] : others;
  const counted = COUNTED.map((name) => [name, tenths(entry.totals[name] - (before?.[name] ?? 0) + (after?.[name] ?? 0))]);
  return {
    ...entry, totals: { ...sumOf(items), ...Object.fromEntries(counted) }, verdict: null, items,
    added_fat: after && { position: others.length, grams: job.grams },
  };
}

/** The day with its entries as the person left them, and with their sums. */
export const dayAsLeft = (day) => day && day.entries.reduce((sums, entry) => {
  const left = asLeft(entry);
  return left === entry ? sums : withChanged(sums, left);
}, day);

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

/** Resolves when none is just being sent for the entry: two changes at once would refuse each other. */
export const fatAtRest = (entry) => new Promise((resolve) => {
  const look = () => {
    if (jobOf(entry)?.state === 'sending') return;
    queued.queue.removeEventListener('change', look);
    resolve();
  };
  queued.queue.addEventListener('change', look);
  look();
});
