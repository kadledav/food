// Days as the server knows them, with the latest state kept so that a screen
// has something to show before the answer comes, or without a signal.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { addDays } from './format.js';

/** How many days back the strip goes. */
const STRIP_DAYS = 28;

const days = new Map();
let strip = null;
/** Grows with every change made here. */
let changes = 0;

/** What the phone remembers from the last time. */
export function recall() {
  const last = remembered('day');
  if (last) days.set(last.date, last);
  strip = remembered('strip');
}

export function forget() {
  days.clear();
  strip = null;
}

export const knownDay = (date) => days.get(date) ?? null;

export async function loadDay(date, today) {
  const before = changes;
  const day = await api.day(date);
  // Read before a change that ended meanwhile, so it may miss it.
  if (before !== changes) return loadDay(date, today);
  days.set(date, day);
  if (date === today) remember('day', day);
  if (strip && day.diet) {
    const fresh = { date, fat_high: day.diet.eaten, missing: missing(day) };
    strip.days = [...strip.days.filter((one) => one.date !== date), ...(day.entries.length ? [fresh] : [])];
  }
  return day;
}

/** Entries without values; an older server does not count them. */
export const missing = (day) => day.missing ?? day.entries.filter((entry) => entry.items.length === 0).length;

/** Is the model still working on something? */
export const isWaiting = (entry) => ['pending', 'running'].includes(entry.analysis?.state);

/** Runs a change on the server; what was read before it ended is not used. */
export async function change(work) {
  try {
    return await work();
  } finally {
    changes += 1;
  }
}

/** Puts an entry that the server has just confirmed among the known ones. */
export function add(entry) {
  changes += 1;
  const day = days.get(entry.date);
  if (!day || day.entries.some(({ id }) => id === entry.id)) return;
  day.entries = [...day.entries, entry].sort((a, b) => a.time.localeCompare(b.time) || a.id - b.id);
  if (day.missing != null) day.missing += 1;
}

/** The last days up to `today`: [{date, eaten, limit, missing}], `eaten` null without a record. */
export function lastDays(today) {
  return Array.from({ length: STRIP_DAYS }, (_, index) => {
    const date = addDays(today, index - STRIP_DAYS + 1);
    const known = strip?.days.find((day) => day.date === date);
    return { date, eaten: known?.fat_high ?? null, limit: strip?.fat_limit ?? null, missing: known?.missing ?? 0 };
  });
}

export async function loadLastDays(today) {
  const { days: read, fat_limit } = await api.statistics(addDays(today, 1 - STRIP_DAYS), today);
  strip = { days: read.map(({ date, fat_high, missing: count }) => ({ date, fat_high, missing: count ?? 0 })), fat_limit };
  remember('strip', strip);
}
