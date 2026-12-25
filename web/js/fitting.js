// What the phone can tell about the fat of a food by itself, before the server
// judges it: only by the last known day, and only whether to look first.

import { dayAsLeft } from './added-fat.js';
import { isCurrent, isWaiting, knownDay } from './diary.js';
import { now } from './format.js';
import { fatLimits } from './person.js';
import { MEAL_JOBS, unsent, unsentBut, unsettled } from './queue.js';
import { withJobs, withoutEntry } from './reckoning.js';
import { sittingAt } from './sitting.js';
import { kindAt, timeOf } from './when.js';

/** Less fat than this changes no verdict. */
const TRIFLE = 1;
/** From how much of the limit a meal is worth a warning, as the server has it. */
const NEAR = 2 / 3;
/** As the server keeps them, so that both compare the same numbers. */
const tenths = (value) => Math.round(value * 10) / 10;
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

/** How far the fat is over the limit of a meal, as the server has it (Fat in diet.rs): 0 not at all, 1 by the upper estimate, 2 likely. */
const overMeal = ({ fat, fat_high: high }, limits) => (tenths(fat) > limits.meal ? 2 : tenths(high) > limits.meal ? 1 : 0);
/** Each is rounded before it is added, as the server does it. */
const together = (all) => all.reduce((sum, one) => ({ fat: tenths(sum.fat + tenths(one.fat ?? 0)), fat_high: tenths(sum.fat_high + tenths(one.fat_high ?? 0)) }), { fat: 0, fat_high: 0 });

/** Null when nobody has said when it was. */
const kindOf = ({ time, meal }) => meal || (time ? kindAt(time) : null);
const clockOf = (moment) => moment.time || timeOf(kindOf(moment));

/** The fat of what the day already has at the meal that is eaten at `moment`: of its `entries` and of `jobs`, `day` is for `withJobs`. */
function atMeal(moment, day, jobs) {
  const kind = kindOf(moment);
  if (kind === null) return together([]);
  const entries = day.entries.filter(({ meal }) => meal === kind);
  const waiting = jobs.filter((job) => job.moment.date === day.date && kindOf(job.moment) === kind);
  const isOfIt = sittingAt(clockOf(moment), [...entries.map(({ time }) => time), ...waiting.map((job) => clockOf(job.moment))]);
  return together([
    ...entries.filter(({ time }) => isOfIt(time)).map(({ totals }) => totals),
    ...withJobs(day, waiting.filter((job) => isOfIt(clockOf(job.moment)))).totals,
  ]);
}

/**
 * What the day of `moment` and its meal have already besides the entry that `isOwn`: {day, meal, earlier}, null when
 * the phone does not know that day. What waits in this phone is counted in. `earlier` {day, meal} is only what
 * stands before it in the diary, by the time and then by the number: nothing else was there "before" for the server.
 */
function besides(moment, isOwn) {
  const known = dayAsLeft(knownDay(moment.date));
  if (!known?.diet) return null;
  const own = known.entries.find(isOwn);
  const others = own ? withoutEntry(known, own) : known;
  // What is being taken back is not there any more.
  const { day } = withJobs(others, unsent(...MEAL_JOBS, 'takeback'));
  const rest = { ...others, entries: day.entries };
  const jobs = unsent(...MEAL_JOBS);
  const at = kindOf(moment) === null ? null : clockOf(moment);
  // A new one gets the highest number, but nobody knows which one what waits here will get.
  const number = own?.id ?? Infinity;
  const before = { ...rest, entries: at === null ? [] : rest.entries.filter(({ time, id }) => time < at || (time === at && id < number)) };
  const sooner = at === null ? [] : jobs.filter((job) => job.moment.date === moment.date && kindOf(job.moment) !== null && clockOf(job.moment) < at);
  return {
    day: day.diet.eaten,
    meal: atMeal(moment, rest, jobs),
    earlier: {
      day: together([...before.entries.map(({ totals }) => totals), ...withJobs(before, sooner).totals]).fat_high,
      meal: atMeal(moment, before, sooner),
    },
  };
}

/**
 * Was the meal over its limit without this food, and has the food made neither the meal nor the day worse
 * (`is_over_without` in diet.rs)? `had` {day, meal} is what was there.
 */
function isBlameless(food, had, limits) {
  const was = overMeal(had.meal, limits);
  if (was === 0 || overMeal(food, limits) > 0) return false;
  return food.fat_high <= TRIFLE
    || (overMeal(together([had.meal, food]), limits) === was && (had.day > limits.day || tenths(had.day + food.fat_high) <= limits.day));
}

/**
 * Which limits food made of `parts` [{fat, fat_high}] goes over that is written to `moment` {date, time, meal},
 * whatever day that is; null when none, or when nobody knows. So null never means that it fits.
 * {level, food, meal, day}: `food` is the fat of the parts, `meal` {fat, fat_high, kind} of what is over the limit of a
 * meal, with a `kind` when that is only together with what was at that meal, `day` {fat_high, isFirst} of the whole
 * day; each of these two is null when its limit is kept. When the meal was over its limit already and the food is not to
 * blame, it is {food, before, isNear} instead: `before` {meal, fat_high} was there earlier, `isNear` says that the food
 * by itself is near the limit.
 * `limits` are those of the person, null when fat is not watched, `isOwn(entry)` tells the entry that this food already
 * is in the diary, and with `isPartly` there is more in the food than the parts say, so it is never without blame.
 * A day that the phone does not know says nothing, then the food is taken by itself.
 * All that the day has at this meal counts against it, also what was eaten later; that never excuses it.
 */
export function overLimits(parts, moment, { limits, isOwn, isPartly = false }) {
  if (!limits) return null;
  const food = together(parts);
  const isTrifle = food.fat_high <= TRIFLE;
  const before = besides(moment, isOwn);
  const alone = overMeal(food, limits);
  const all = before && together([before.meal, food]);
  const ofDay = before && tenths(before.day + food.fat_high);
  if (before && !isPartly && isBlameless(food, before.earlier, limits) && isBlameless(food, before, limits)) {
    return { food, before: { meal: kindOf(moment), fat_high: before.earlier.meal.fat_high }, isNear: food.fat_high > limits.meal * NEAR + 1e-6 };
  }
  const isWorse = all !== null && !isTrifle && overMeal(all, limits) > alone;
  const meal = isWorse ? { ...all, kind: kindOf(moment) } : alone > 0 ? { ...food, kind: null } : null;
  const day = before && !isTrifle && ofDay > limits.day ? { fat_high: ofDay, isFirst: before.day === 0 } : null;
  if (!meal && !day) return null;
  return { level: meal && overMeal(meal, limits) === 2 ? 'avoid' : 'careful', food, meal, day };
}

/** What surely changes no fat of any day: the values of a food change nothing that is written already, and what was only scanned nobody has eaten yet. */
const HARMLESS = ['weight', 'waist', 'trouble', 'mark', 'question', 'table', 'recipe', 'food', 'scan'];
/**
 * Does the queue hold anything that may change the fat of the known day? What
 * was refused too: it was eaten, and nobody counts it. What nobody knows the
 * day of is taken as of this one. `own` is the key of the scan that is just judged.
 */
function isWaitingFor(day, own) {
  return unsettled(day.date, own).length > 0 || unsentBut(...HARMLESS).some(({ kind, moment, entry, what }) => {
    // Only these make entries, so only of them something can be taken back.
    if (kind === 'takeback' && !MEAL_JOBS.includes(what.kind)) return false;
    const at = moment ?? what?.moment;
    return (!at && !entry) || at?.date === day.date || day.entries.some(({ id }) => id === entry?.id);
  });
}

/** Does nobody know yet, or at all, how much fat this entry has? */
const isUnknown = (entry) => isWaiting(entry) || entry.items.length === 0 || entry.unknown?.length > 0;

/**
 * What the phone can say at once about food that is eaten at `moment`, null
 * when only the server can judge it: at another meal than the present one,
 * with anything of the day that waits in this phone or whose values are not
 * known, or when the day was not loaded just now. `own` is the key of its scan. Never milder than the server:
 * all that the day has at this meal counts, however long ago it was.
 * {level, isOver, left, all}: `isOver` when it has more than `left`, which is
 * how much fat still fits, `all` {fat, fat_high} of the meal together with this,
 * null when it is the first or a trifle.
 */
export function atOnce({ fat, fat_high: high }, { date, time, meal }, own) {
  const limits = fatLimits();
  const day = date === now().date ? knownDay(date) : null;
  if (!limits || day?.now?.left == null || !isCurrent(date) || day.entries.some(isUnknown)) return null;
  const present = day.now.meal;
  if ((meal || (time && kindAt(time))) !== present || kindAt(now().time) !== present || isWaitingFor(day, own)) return null;
  const isTrifle = tenths(high) <= TRIFLE;
  const before = isTrifle ? [] : day.entries.filter((entry) => entry.meal === present);
  const sum = (name, own) => tenths(before.reduce((all, { totals }) => all + totals[name], tenths(own)));
  const [likely, most] = [sum('fat', fat), sum('fat_high', high)];
  const left = leftNow(date);
  const isOver = !isTrifle && tenths(high) > left;
  return {
    level: likely > limits.meal ? 'avoid' : isOver || most > limits.meal * NEAR + 1e-6 ? 'careful' : 'ok',
    isOver, left: Math.max(left, 0), all: before.length > 0 ? { fat: likely, fat_high: most } : null,
  };
}

/** The same of the food by itself, whatever else was eaten: only what speaks against it is sure then. */
export function byItselfAtOnce({ fat, fat_high: high }) {
  const { meal } = fatLimits();
  const level = tenths(fat) > meal ? 'avoid' : tenths(high) > meal * NEAR + 1e-6 ? 'careful' : 'ok';
  return { level, isOver: false, left: null, all: null };
}
