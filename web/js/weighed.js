// What the person says about the weight of a food in a meal, over the estimate.
// It waits in the queue and counts at once; the verdict only the server says.

import { isAbout, isSameFood, isSoMuch, rememberFormer, reweighed } from './amounts.js';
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

/**
 * Was a larger weight of a food refused than the entry has? Mostly because somebody else has weighed it since, so
 * what it weighed before does not matter. Of the food at `but` it is just being said anew.
 */
export const lacksWeight = (entry, but = null) => jobsOf(entry).some((job) => {
  const item = entry.items[job.position];
  return isRefused(job) && job.position !== but && item !== undefined && isSameFood(job.food, item) && job.grams > item.grams && !isSoMuch(job.grams, item.grams);
});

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
  const now = { grams: food.grams, portion };
  const isSuch = (one) => one.portion === portion && isSoMuch(one.grams, grams);
  const job = jobAt(entry, position);
  const waiting = job && !isRefused(job) ? job : null;
  // What the entry has decides whether there is anything to do, never what it had before. Once a request may be on
  // its way, only another one makes it sure.
  if (!waiting?.tried && [now, ...(waiting ? [] : seen)].every(isSuch)) {
    if (job) await queued.discard(job.key);
    return true;
  }
  const from = [...(waiting?.from ?? []), now, ...seen, ...(waiting?.tried ? [{ grams: waiting.grams, portion: waiting.portion }] : [])];
  rememberFormer(entry, position, grams);
  if (waiting) return queued.revise(waiting.key, { food, from, grams, portion });
  if (job) await queued.discard(job.key);
  return (await queued.send({ kind: 'amount', entry: { id: entry.id }, position, food, from, grams, portion })).safe;
}
