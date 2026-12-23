// Meals on their way to the server. Each is kept in the phone with its key
// until the server confirms it, so it survives a lost signal, a reload and a
// closed app, and is never written twice.
//
// A meal: {key, user, state, note, moment, small, large, created, problem}.
// `state` is `draft` (not confirmed by the person yet), `waiting`, `sending`
// or `refused` (the server will not take it as it is). The pictures are kept
// as ArrayBuffers, which every Safari can store.

import { ApiError, Conflict, LoginNeeded, sendMeal, session } from './api.js';
import { forgetMeal, storeMeal, storedMeals } from './device.js';

const FIRST_PAUSE_MS = 3000;
const LONGEST_PAUSE_MS = 30_000;

/** Tells `change`, `sent` (detail: the entry) and `logout`. */
export const queue = new EventTarget();
const tell = (type, detail) => queue.dispatchEvent(new CustomEvent(type, { detail }));

const meals = new Map();
const loaded = storedMeals().then(
  (stored) => {
    // What was being sent when the page went away has to be sent again.
    for (const meal of stored) meals.set(meal.key, { ...meal, state: meal.state === 'sending' ? 'waiting' : meal.state });
  },
  () => {},
);

/** Whose meals these are; the last known one also after the login ran out. */
let user = null;
let paused = true;
let sending = false;
let failures = 0;
let timer = 0;

const mine = (...states) => [...meals.values()]
  .filter((meal) => meal.user === user && states.includes(meal.state))
  .sort((a, b) => a.created - b.created);

/** Meals of the person not confirmed by the server, from the oldest. */
export const unsent = () => mine('waiting', 'sending', 'refused');

/** How many wait in this phone, whoever they belong to. */
export async function waitingInPhone() {
  await loaded;
  return [...meals.values()].filter((meal) => meal.state !== 'draft').length;
}

export async function startSending(owner) {
  await loaded;
  user = owner;
  paused = false;
  sendNow();
}

/** The meals stay, also those still being written, until somebody logs in. */
export function stopSending() {
  paused = true;
  clearTimeout(timer);
}

/** A key that needs no secure context, unlike crypto.randomUUID. */
function newKey() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  bytes[6] = (bytes[6] & 0x0f) | 0x40;
  bytes[8] = (bytes[8] & 0x3f) | 0x80;
  const hex = [...bytes].map((byte) => byte.toString(16).padStart(2, '0')).join('');
  return [hex.slice(0, 8), hex.slice(8, 12), hex.slice(12, 16), hex.slice(16, 20), hex.slice(20)].join('-');
}

/** Resolves to false when the phone could not store it: then it lives only in this page. */
async function keep(meal) {
  meals.set(meal.key, meal);
  try {
    await storeMeal(meal);
    return true;
  } catch {
    return false;
  }
}

async function drop(key) {
  meals.delete(key);
  // One that stays stored is sent again with the same key, which is harmless.
  await forgetMeal(key).catch(() => {});
}

/** A picture that is not confirmed yet, so that the phone cannot lose it. */
export async function keepDraft({ small, large, date }) {
  await loaded;
  const draft = {
    key: newKey(), user, state: 'draft', created: Date.now(), note: '', moment: { date }, problem: null,
    small: await small.arrayBuffer(), large: await large.arrayBuffer(),
  };
  await keep(draft);
  return draft;
}

export async function leftDraft() {
  await loaded;
  return mine('draft')[0] ?? null;
}

export const dropDraft = (draft) => drop(draft.key);

/** Hands a meal over for sending. `draft` is its picture, or null for a text. */
export async function send({ draft, note, moment }) {
  await loaded;
  const meal = {
    small: null, large: null, key: newKey(), user, ...draft,
    note, moment, state: 'waiting', created: Date.now(), problem: null,
  };
  const safe = await keep(meal);
  tell('change');
  sendNow();
  return safe;
}

export async function discard(key) {
  if (meals.get(key)?.state === 'sending') return;
  await drop(key);
  tell('change');
}

/** One that was refused may pass now, for example after a repair of the server. */
export function tryAgain(key) {
  const meal = meals.get(key);
  if (meal?.state === 'refused') Object.assign(meal, { state: 'waiting', problem: null });
  sendNow();
}

/** Without waiting for the next planned try. */
export function sendNow() {
  failures = 0;
  pass();
}

async function pass() {
  if (sending || paused) return;
  sending = true;
  clearTimeout(timer);
  const tried = new Set();
  try {
    for (;;) {
      const next = mine('waiting').find((meal) => !tried.has(meal.key));
      if (!next) break;
      tried.add(next.key);
      if (!await deliver(next)) break;
    }
  } finally {
    sending = false;
  }
  if (!paused && mine('waiting').length > 0) {
    timer = setTimeout(pass, Math.min(FIRST_PAUSE_MS * 2 ** failures, LONGEST_PAUSE_MS));
    failures += 1;
  }
}

/** Resolves to false when it makes no sense to try the next one now. */
async function deliver(meal) {
  meal.state = 'sending';
  tell('change');
  const settle = (state, problem) => {
    Object.assign(meal, { state, problem });
    tell('change');
  };
  try {
    const meta = { key: meal.key, note: meal.note, ...meal.moment };
    const pictures = meal.small ? [new Blob([meal.small]), new Blob([meal.large])] : [];
    const entry = await sendMeal(meta, ...pictures);
    await drop(meal.key);
    tell('sent', entry);
    return true;
  } catch (problem) {
    if (!(problem instanceof ApiError)) {
      settle('waiting', null);
      throw problem;
    }
    if (problem instanceof Conflict) {
      // It did arrive once, and was deleted since.
      await drop(meal.key);
      tell('change');
      return true;
    }
    const cause = problem.unreachable ? await refusal() : problem;
    if (cause instanceof LoginNeeded) {
      settle('waiting', null);
      tell('logout');
      return false;
    }
    if (cause && !cause.passing) {
      settle('refused', cause.message);
      await storeMeal(meal).catch(() => {});
      return true;
    }
    settle('waiting', cause ? cause.message : 'Čeká na signál, odešle se samo.');
    return !problem.unreachable;
  }
}

/**
 * A refusal that comes before the whole picture was read looks like a lost
 * connection. The session tells what really happened; null: the connection.
 */
async function refusal() {
  const state = await session().catch(() => null);
  if (!state) return null;
  if (state.state !== 'in' || state.user.id !== user) return new LoginNeeded('Přihlášení vypršelo.', 401);
  if (!state.analyses.available) return new ApiError('Rozbor není na serveru zapnutý.', 422);
  return null;
}

addEventListener('online', sendNow);
document.addEventListener('visibilitychange', () => { if (!document.hidden) sendNow(); });
