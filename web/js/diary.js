// Days as the server knows them, with the latest state kept so that a screen
// has something to show before the answer comes, or without a signal. What the
// server has just confirmed is counted in at once.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { addDays } from './format.js';
import { lastTime } from './last.js';
import { CHANGE_JOBS, MEAL_JOBS, queue } from './queue.js';
import { withChanged, withEntry, withoutEntry } from './reckoning.js';
import { STRONGEST } from './troubles.js';

/** How many days back the strip goes. */
const STRIP_DAYS = 28;
/** The server takes no later ones. */
const DAYS_AHEAD = 7;

const days = new Map();
let strip = null;
/** The day that the phone remembers. */
let kept = null;
/** Grows with every change made here. */
let changes = 0;
/** When something eaten was changed here the last time; what was before this page nobody knows. */
const changed = lastTime(Date.now());
export const changedAt = changed.at;
function noteChange() {
  changes += 1;
  changed.note();
}

/** An older day says nothing sure: another phone may have written something since. */
const CURRENT_MS = 35_000;
/** The limits of fat that came with the last answer: {at, limits}, null before the first one; `at` is when it was asked for, -Infinity when it is only remembered. */
let told = null;
export const limitsTold = () => told;
/** When each day was asked for the last time, of those that came. */
const loaded = new Map();
let doubted = 0;
/** What is known of the days is not sure any more until they are loaded again. */
export const doubt = () => { doubted = Date.now(); };
/** Is the known day `date` surely as the server has it? */
export function isCurrent(date) {
  const at = loaded.get(date);
  const age = Date.now() - at;
  return at !== undefined && age >= 0 && age <= CURRENT_MS && at >= doubted && at >= changedAt();
}

/** What the phone remembers from the last time. */
export function recall() {
  const last = remembered('day');
  // One kept by an older version of the app may lack something.
  if (last?.meals) {
    keepDay(last);
    told = { at: -Infinity, limits: last.diet?.limits ?? null };
  }
  strip = remembered('strip');
}

export function forget() {
  days.clear();
  loaded.clear();
  told = null;
  strip = null;
  kept = null;
}

function keepDay(day) {
  kept = day.date;
  days.set(day.date, day);
}

function know(day) {
  days.set(day.date, day);
  if (day.date === kept) remember('day', day);
}

/** The entries of the day that the phone knows, by their numbers. */
export const knownEntries = (date) => (days.get(date)?.entries ?? []).map(({ id }) => id);
/** What the phone knows about this entry, null when nothing. */
export const knownEntry = (id) => [...days.values()].flatMap(({ entries }) => entries).find((one) => one.id === id) ?? null;
export const knownDay = (date) => days.get(date) ?? null;

export async function loadDay(date, today) {
  const before = changes;
  const at = Date.now();
  const day = await api.day(date).catch((problem) => {
    loaded.delete(date);
    throw problem;
  });
  // Read before a change that ended meanwhile, so it may miss it.
  if (before !== changes) return loadDay(date, today);
  if (date === today) kept = today;
  know(day);
  loaded.set(date, at);
  if (at >= (told?.at ?? 0)) told = { at, limits: day.diet?.limits ?? null };
  if (strip && day.diet) {
    const fresh = { date, fat_high: day.diet.eaten, missing: day.missing };
    strip.days = [...strip.days.filter((one) => one.date !== date), ...(day.entries.length ? [fresh] : [])];
  }
  return day;
}

/** Is the model still working on something? */
export const isWaiting = (entry) => ['pending', 'running'].includes(entry.analysis?.state);

/** Runs a change on the server; what was read before it ended is not used. */
export async function change(work) {
  try {
    return await work();
  } finally {
    noteChange();
  }
}

/** Puts an entry that the server has just confirmed among the known ones. */
export function add(entry) {
  noteChange();
  const day = days.get(entry.date);
  if (day && !day.entries.some(({ id }) => id === entry.id)) know(withEntry(day, entry));
}

function remove(id) {
  noteChange();
  for (const day of days.values()) {
    const entry = day.entries.find((one) => one.id === id);
    if (entry) know(withoutEntry(day, entry));
    if (day.strong?.some((one) => one.entry_id === id)) know({ ...days.get(day.date), strong: day.strong.filter((one) => one.entry_id !== id) });
  }
}

/** Gives the known entry with this number another content. */
function replace(id, next) {
  for (const day of days.values()) {
    if (day.entries.some((one) => one.id === id)) know({ ...day, entries: day.entries.map((one) => (one.id === id ? next(one) : one)) });
  }
}

/** Takes the trouble with this number away from the known days; `day.troubles` are those without a meal. */
function dropTrouble(id) {
  const isOther = (one) => one.id !== id;
  for (const day of days.values()) {
    if (![...day.troubles ?? [], ...day.strong ?? []].every(isOther)) know({ ...day, troubles: (day.troubles ?? []).filter(isOther), strong: (day.strong ?? []).filter(isOther) });
  }
}
/** Today knows the strong ones of the last days too, also after the app was closed without a signal. */
function addStrong(trouble) {
  const today = days.get(kept);
  if (today && trouble.strength === STRONGEST) know({ ...today, strong: [...(today.strong ?? []).filter((one) => one.id !== trouble.id), trouble] });
}
/** Puts a trouble without a meal that the server has just confirmed among the known ones. */
export function addTrouble(trouble) {
  dropTrouble(trouble.id);
  const day = days.get(trouble.date);
  if (day) know({ ...day, troubles: [...(day.troubles ?? []), trouble].sort((a, b) => a.time.localeCompare(b.time)) });
  addStrong(trouble);
}
function markEntry(entry, trouble) {
  // What it was marked with before may be among the strong ones.
  const before = knownEntry(entry.id)?.trouble ?? [...days.values()].flatMap(({ strong = [] }) => strong).find((one) => one.entry_id === entry.id);
  if (before) dropTrouble(before.id);
  replace(entry.id, (one) => ({ ...one, trouble }));
  if (trouble) addStrong(trouble);
}

/** The sums of the day are counted here until the server says them. */
const recount = (_, fresh) => { if (fresh && days.has(fresh.date)) know(withChanged(days.get(fresh.date), fresh)); };
/** Where to put what a job of the queue made, when it was no meal. */
const MADE = {
  trouble: (_, trouble) => addTrouble(trouble),
  // Its values are the same until the model is ready.
  correct: ({ entry }, fresh) => { if (fresh) replace(entry.id, () => fresh); },
  note: ({ entry }, fresh) => { if (fresh) replace(entry.id, () => fresh); },
  fat: recount,
  amount: recount,
  mark: ({ entry, moved = [] }, trouble) => {
    markEntry(entry, trouble);
    if (trouble) moved.forEach(dropTrouble);
  },
};
queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (MEAL_JOBS.includes(job.kind)) add(result);
  else {
    if (CHANGE_JOBS.includes(job.kind)) noteChange();
    else changes += 1;
    MADE[job.kind]?.(job, result);
  }
});
queue.addEventListener('gone', ({ detail: { job } }) => {
  if (job.what?.trouble) dropTrouble(job.what.trouble);
  if (job.entry) remove(job.entry.id);
  // Nobody knows which one it was, so what is being read now may still have it.
  else noteChange();
});

/**
 * The last days up to `today`: [{date, eaten, limit, missing}], `eaten` null
 * without a record. Later ones are there only up to the last with one: something
 * was put aside for tomorrow, or a clock was wrong and it must not get lost.
 */
export function lastDays(today) {
  let length = STRIP_DAYS + DAYS_AHEAD;
  while (length > STRIP_DAYS && !strip?.days.some(({ date }) => date === addDays(today, length - STRIP_DAYS))) length -= 1;
  return Array.from({ length }, (_, index) => {
    const date = addDays(today, index - STRIP_DAYS + 1);
    const known = strip?.days.find((day) => day.date === date);
    return { date, eaten: known?.fat_high ?? null, limit: strip?.fat_limit ?? null, missing: known?.missing ?? 0 };
  });
}

export async function loadLastDays(today) {
  const { days: read, fat_limit } = await api.statistics(addDays(today, 1 - STRIP_DAYS), addDays(today, DAYS_AHEAD));
  strip = { days: read.map(({ date, fat_high, missing: count }) => ({ date, fat_high, missing: count ?? 0 })), fat_limit };
  remember('strip', strip);
}
