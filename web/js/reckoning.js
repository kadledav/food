// A day with something counted in or out by the phone, for the time before the
// server says its own sums. Everything here is pure.

import { COUNTED, sumOf } from './nutrients.js';
import { isSame, ofPortion } from './portion.js';

const tenths = (value) => Math.round(value * 10) / 10;

/** The day with `food` {totals, meal} counted `sign` times, 1 or -1. */
function counted(day, { totals, meal }, sign) {
  const { diet, energy } = day;
  const sum = (before, more) => Math.max(0, tenths(before + sign * more));
  const fat = diet && sum(diet.eaten, totals.fat_high);
  const kcal = energy && Math.round(sum(energy.eaten, totals.kcal));
  // Of a job it is not known yet which meal the server will put it to.
  const known = meal === null || day.meals.some((one) => one.meal === meal);
  const meals = known ? day.meals : [...day.meals, { meal, fat_high: 0, missing: 0, verdict: null }];
  return {
    ...day,
    // The server counts by meals, so this one it has to say anew.
    now: null,
    // The details of a label would not be right after a food is out again: who shows them, sums them.
    totals: Object.fromEntries(Object.entries(day.totals).filter(([name]) => COUNTED.includes(name)).map(([name, value]) => [name, sum(value, totals[name] ?? 0)])),
    diet: diet && { ...diet, eaten: fat, left: Math.max(0, tenths(diet.limits.day - fat)) },
    energy: energy && { ...energy, eaten: kcal, left: Math.max(0, energy.target - kcal) },
    // What is one meal and what it was like only the server says.
    meals: meals.map((one) => (one.meal === meal ? { ...one, fat_high: sum(one.fat_high, totals.fat_high), verdict: null } : one)),
  };
}

const lacking = (part, count) => part && { ...part, missing: part.missing + count };
/** A day or an answer whose `count` more meals are in no sum: what its `diet` and `energy` say is left is only a bound. */
export const bounded = (day, count) => ({ ...day, diet: lacking(day.diet, count), energy: lacking(day.energy, count) });

/** The day with `count` more meals of which nobody knows the values. */
const unknown = (day, count) => ({ ...bounded(lacking(day, count), count), now: null });

/** Something in it that nobody knows is in no sum. */
const isPartly = (food) => food?.unknown?.length > 0;
function reckon(day, entry, sign) {
  const known = entry.items.length > 0 ? counted(day, entry, sign) : day;
  return entry.items.length === 0 || isPartly(entry) ? unknown(known, sign) : known;
}

export function withEntry(day, entry) {
  const entries = [...day.entries, entry].sort((a, b) => a.time.localeCompare(b.time) || a.id - b.id);
  return { ...reckon(day, entry, 1), entries };
}

export const withoutEntry = (day, entry) => ({ ...reckon(day, entry, -1), entries: day.entries.filter(({ id }) => id !== entry.id) });

/** The day with `entry` in the place of the one with its number. */
export function withChanged(day, entry) {
  const before = day.entries.find(({ id }) => id === entry.id);
  return before ? withEntry(withoutEntry(day, before), entry) : day;
}

/** `entry` with other `items`, without a verdict: that would be about something else, and only the server says it. */
export function withItems(entry, items) {
  const sum = (all, name) => all.reduce((before, item) => before + item[name], 0);
  const counted = COUNTED.map((name) => [name, tenths(entry.totals[name] - sum(entry.items, name) + sum(items, name))]);
  return { ...entry, totals: { ...sumOf(items), ...Object.fromEntries(counted) }, verdict: null, items };
}

/** The day if `food` {totals} was eaten too. */
export const withFood = (day, { totals }) => counted(day, { totals, meal: null }, 1);

/** The values of a job, null when nobody knows them yet. */
function valuesOf({ kind, dish, source, totals, factor }) {
  if (kind === 'dish') return dish.totals ? ofPortion(dish.totals, factor) : null;
  if (kind !== 'again' || totals?.fat_high === undefined) return null;
  // The one of the diary was written with some portion, and that is all of it.
  if (source.entry) return factor === null ? totals : null;
  return ofPortion(totals, factor ?? 1);
}

/** Did the server get this job although its answer was lost? Then its entry is on the day. */
const arrived = (job, entries) => (job.tried
  ? entries.find(({ id, time, title, portion, analysis }) => !job.others?.includes(id) && time === job.moment.time && (job.kind === 'meal'
    ? analysis !== null && [job.note, job.first].includes(analysis.note ?? '')
    : title === (job.dish ?? job).title && (job.factor === null || isSame(portion, job.factor))))
  : undefined);

/**
 * The day as it will be when `jobs` get to the server: those that write a
 * meal, and `takeback`. What the server has refused will not get there as it
 * is, so it changes nothing. Returns {day, left, partly, totals}: `left` are the jobs that are
 * not on the day yet, `partly` how many of them have something in it that is in no sum,
 * `totals` the values of those that have them.
 */
export function withJobs(day, jobs) {
  let result = day;
  /** Each entry stands for one job at most. */
  let free = day.entries;
  const left = [];
  let partly = 0;
  const all = [];
  for (const job of jobs) {
    const { kind, what, entry, state } = job;
    if (state === 'refused') {
      if (kind === 'takeback' || job.moment.date === day.date) left.push(job);
      continue;
    }
    if (kind === 'takeback') {
      const gone = entry ? free.find(({ id }) => id === entry.id) : what.moment && arrived(what, free);
      if (gone) {
        free = free.filter((one) => one !== gone);
        result = withoutEntry(result, gone);
      }
      left.push(job);
      continue;
    }
    if (job.moment.date !== day.date) continue;
    const there = arrived(job, free);
    if (there) free = free.filter((one) => one !== there);
    else {
      left.push(job);
      const totals = valuesOf(job);
      if (totals) {
        result = withFood(result, { totals });
        all.push(totals);
      }
      if (!totals || job.unknown) result = unknown(result, 1);
      if (totals && job.unknown) partly += 1;
    }
  }
  return { day: result, left, partly, totals: all };
}
