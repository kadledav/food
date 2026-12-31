// What the person says about the weight of a food in a meal, over the estimate.
// It waits in the queue and counts at once; the verdict only the server says.

import { isAbout, isSoMuch, rememberFormer, reweighed } from './amounts.js';
import { asKept } from './nutrients.js';
import { scaled } from './portion.js';
import * as queued from './queue.js';
import { withItems } from './reckoning.js';

const jobsOf = ({ id }) => queued.unsent('amount').filter(({ entry }) => entry.id === id);
const jobAt = (entry, position) => jobsOf(entry).find((job) => job.position === position);
const isRefused = ({ state }) => state === 'refused';

/** Is this food one whose weight is known, and which has no buttons of its own? */
export const hasWeight = (entry, position) => {
  const { grams, added } = entry.items[position];
  return grams > 0 && !added;
};

/** `entry` with so many `grams`, eaten, of the food at `position`. */
export function withGrams(entry, position, grams) {
  const [item] = scaled([reweighed(entry, position, grams)[position]], entry.portion);
  return withItems(entry, entry.items.map((one, index) => (index === position ? asKept(item) : one)));
}

/** The entry with the weights as the person left them. */
export const withWeights = (entry) => jobsOf(entry).filter((job) => !isRefused(job) && isAbout(job, entry) && !isSoMuch(entry.items[job.position].grams, job.grams))
  .reduce((left, { position, grams }) => withGrams(left, position, grams), entry);

/** May the server still get a change of a weight from this phone? */
export const isWeightUnsent = (entry) => jobsOf(entry).length > 0;

/** Is it still going to change one? */
export const isWeightComing = (entry) => jobsOf(entry).some((job) => !isRefused(job));

/** What the person should know about them on their way to the server: [{key, name, grams, unit, state, problem}], `grams` as eaten. */
export const weightsOnWay = (entry) => jobsOf(entry).filter(({ problem, slow }) => problem || slow)
  .map(({ key, food: { name, unit }, grams, state, problem }) => ({ key, name, grams, unit, state, problem }));

/** One line for the day about them, or null. */
export function weightWords(entry) {
  const ways = weightsOnWay(entry);
  if (ways.length === 0) return null;
  return ways.some(isRefused) ? 'Množství se nezměnilo, otevři jídlo' : 'Změna množství čeká na odeslání';
}

/**
 * So many `grams` of the food at `position` were eaten. `entry` is as the
 * server has it for what this phone knows, `seen` [{grams, portion}] what else
 * the person was shown that it weighs: something may have got to the server
 * a moment ago. Resolves to false when the phone could not store it.
 */
export async function setGrams(entry, position, grams, seen = []) {
  const { portion } = entry;
  const food = entry.items[position];
  const isSuch = (one) => one.portion === portion && isSoMuch(one.grams, grams);
  const job = jobAt(entry, position);
  if (job && !isRefused(job)) {
    // What has never left the phone needs no taking back, else the server may have any of those that were on their way.
    const from = job.tried ? [...job.from, { grams: job.grams, portion: job.portion }] : job.from;
    if (from.every(isSuch)) {
      await queued.discard(job.key);
      return true;
    }
    return queued.revise(job.key, { food, from, grams, portion });
  }
  if (job) await queued.discard(job.key);
  const from = [{ grams: food.grams, portion }, ...seen];
  if (from.every(isSuch)) return true;
  rememberFormer(entry, position);
  return (await queued.send({ kind: 'amount', entry: { id: entry.id }, position, food, from, grams, portion })).safe;
}
