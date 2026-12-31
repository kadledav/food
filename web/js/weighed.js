// What the person says about the weight of a food in a meal, over the estimate.
// It waits in the queue and counts at once; the verdict only the server says.

import { isSoMuch, rememberFormer, reweighed, wholeItem } from './amounts.js';
import { asKept } from './nutrients.js';
import { portionOf, scaled } from './portion.js';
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
  const { portion } = entry;
  const [item] = scaled([reweighed(entry, position, grams / portion)[position]], portion);
  return withItems(entry, entry.items.map((one, index) => (index === position ? asKept(item) : one)));
}

/** Does the server have still what the change was about? Else it is going to refuse it. */
function isAbout({ position, name, from, sent }, entry) {
  const item = portionOf(entry).items[position];
  return item?.name === name && [from, ...sent].some((grams) => isSoMuch(entry, item.grams, grams));
}

/** The entry with the weights as the person left them. */
export const withWeights = (entry) => jobsOf(entry).filter((job) => !isRefused(job) && isAbout(job, entry) && !isSoMuch(entry, wholeItem(entry, job.position).grams, job.grams))
  .reduce((left, { position, grams }) => withGrams(left, position, grams * entry.portion), entry);

/** May the server still get a change of a weight from this phone? */
export const isWeightUnsent = (entry) => jobsOf(entry).length > 0;

/** What the person should know about them on their way to the server: [{key, name, grams, unit, state, problem}], `grams` as eaten. */
export const weightsOnWay = (entry) => jobsOf(entry).filter(({ problem, slow }) => problem || slow)
  .map(({ key, name, grams, unit, state, problem }) => ({ key, name, grams: grams * entry.portion, unit, state, problem }));

/** One line for the day about them, or null. */
export function weightWords(entry) {
  const ways = weightsOnWay(entry);
  if (ways.length === 0) return null;
  return ways.some(isRefused) ? 'Množství se nezměnilo, otevři jídlo' : 'Změna množství čeká na odeslání';
}

/**
 * So many `grams` of the food at `position` were eaten. `entry` is as the server
 * has it. Resolves to false when the phone could not store it.
 */
export async function setGrams(entry, position, grams) {
  const { name, unit = 'g', grams: from } = wholeItem(entry, position);
  const wanted = grams / entry.portion;
  const job = jobAt(entry, position);
  if (job && !isRefused(job)) {
    // What has never left the phone needs no taking back.
    if (!job.tried && isSoMuch(entry, wanted, job.from)) {
      await queued.discard(job.key);
      return true;
    }
    // The server may have any of those that were on their way.
    return queued.revise(job.key, { grams: wanted, sent: [...job.sent, job.grams] });
  }
  if (job) await queued.discard(job.key);
  if (isSoMuch(entry, wanted, from)) return true;
  rememberFormer(entry, position);
  return (await queued.send({ kind: 'amount', entry: { id: entry.id }, position, name, unit, from, sent: [], grams: wanted })).safe;
}
