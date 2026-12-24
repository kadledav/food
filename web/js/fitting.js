// What the phone can tell about the fat of a food by itself, before the server
// judges it: only by the last known day, and only whether to look first.

import { dayAsLeft } from './added-fat.js';
import { knownDay } from './diary.js';
import { now } from './format.js';
import { fatLimits } from './person.js';
import { MEAL_JOBS, unsent } from './queue.js';
import { withJobs } from './reckoning.js';

/** Less fat than this changes no verdict. */
const TRIFLE = 1;
/**
 * What may be eaten now, null when it is not known or `date` is another day.
 * What waits in this phone is counted in, which the server cannot do.
 */
function leftNow(date) {
  const day = date === now().date ? knownDay(date) : null;
  if (day?.now?.left == null) return null;
  const { diet } = withJobs(dayAsLeft(day), unsent(...MEAL_JOBS, 'takeback')).day;
  return Math.min(diet?.left ?? Infinity, day.now.left);
}

/** The likely fat is over the limit of a meal, or today over what earlier food has left of it. */
export function isTooFat({ fat, fat_high: high }, date) {
  const limits = fatLimits();
  if (!limits) return false;
  const left = leftNow(date);
  return fat > limits.meal || (left != null && high > TRIFLE && fat > left);
}

/**
 * What the phone can say about it at once: {fits, left, level}, `left` is how
 * much fat still fits and `level` as in a verdict, never a stricter one than
 * the server would give. Null when nobody knows what is left.
 */
export function atOnce({ fat, fat_high: high }, date) {
  const left = leftNow(date);
  if (left == null) return null;
  const fits = high <= Math.max(left, TRIFLE);
  return { fits, left: Math.max(left, 0), level: fits ? 'ok' : fat > (fatLimits()?.meal ?? Infinity) ? 'avoid' : 'careful' };
}
