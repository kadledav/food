// What the phone can tell about the fat of a food by itself, before the server
// judges it: only by the last known day, and only whether to look first.

import { knownDay } from './diary.js';
import { now } from './format.js';
import { fatLimits } from './person.js';

/** Less fat than this changes no verdict. */
const TRIFLE = 1;
/** What may be eaten now, null when it is not known or `date` is another day. */
const leftNow = (date) => (date === now().date ? knownDay(date)?.now?.left ?? null : null);

/** The likely fat is over the limit of a meal, or today over what earlier food has left of it. */
export function isTooFat({ fat, fat_high: high }, date) {
  const limits = fatLimits();
  if (!limits) return false;
  const left = leftNow(date);
  return fat > limits.meal || (left != null && high > TRIFLE && fat > left);
}

/** Even the most fat that may be in it fits; false also when nobody knows. */
export function surelyFits({ fat_high: high }, date) {
  const left = leftNow(date);
  return left != null && high <= left;
}
