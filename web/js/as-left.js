// A meal as the person left it in this phone: what they changed in it and the
// server does not have yet, the weights and the added fat, counts at once.

import { fatOnWay, fatWords, isFatUnsent, lacksFat, withFat } from './added-fat.js';
import { ApiError } from './api.js';
import * as queued from './queue.js';
import { withChanged, withJobs } from './reckoning.js';
import { isWeightComing, isWeightUnsent, lacksWeight, weightsOnWay, weightWords, withWeights } from './weighed.js';

/** The kinds of jobs that this is about. */
const KINDS = ['fat', 'amount'];

/** The entry with these changes, without a verdict while that would be about something else. */
export function asLeft(entry) {
  const left = withFat(withWeights(entry));
  if (left === entry) return entry;
  // It is no revision of the server, so nothing that is remembered of one is about it. A note will find it changed by hand.
  return { ...left, revision: null, on_note: ['estimate', 'unsure'].includes(entry.on_note) ? 'either' : entry.on_note };
}

/** The day with its entries as the person left them, and with their sums. */
export const dayAsLeft = (day) => day && day.entries.reduce((sums, entry) => {
  const left = asLeft(entry);
  return left === entry ? sums : withChanged(sums, left);
}, day);

/** The day as this phone knows it, also with the meals that wait here to be written or deleted: as from `withJobs`. */
export const dayInPhone = (day) => withJobs(dayAsLeft(day), queued.unsent(...queued.MEAL_JOBS, 'takeback'));

/** May the server still get such a change of it from this phone? */
export const isChangeUnsent = (entry) => isFatUnsent(entry) || isWeightUnsent(entry);

/** Does one wait for more than a moment? Another change would meet it, and one of them would be refused. */
export const isChangeStuck = (entry) => [fatOnWay(entry), ...weightsOnWay(entry)].some((way) => ['waiting', 'sending'].includes(way?.state));

/** Did the server refuse more of something in it than the entry has, so that at least that much is in no sum? */
export const lacksMore = (entry, but = null) => lacksFat(entry) || lacksWeight(entry, but);

/** Is something that was eaten with it in no value of it? Then they are "at least" that. `but` is the position of a food whose weight is just being said. */
export const isPartlyKnown = (entry, but = null) => entry.unknown?.length > 0 || lacksMore(entry, but);

/** One line for the day about them, or null. */
export const changeWords = (entry) => weightWords(entry) ?? fatWords(entry);

/** Resolves when none is just being sent for the entry: two changes at once would refuse each other. */
export const changesAtRest = ({ id }) => new Promise((resolve) => {
  const look = () => {
    if (queued.unsent(...KINDS).some(({ entry, state }) => entry.id === id && state === 'sending')) return;
    queued.queue.removeEventListener('change', look);
    resolve();
  };
  queued.queue.addEventListener('change', look);
  look();
});

/**
 * To be asked before another part of the portion is chosen: a weight says how much was eaten, so one that came
 * after the part would undo it.
 */
export function expectWeights(entry) {
  if (isWeightComing(entry)) throw new ApiError('Nejdřív se musí odeslat změna množství, porci změň potom.', 409);
}
