// Things on their way to the server: meals, questions and chosen dishes. Each
// is kept in the phone with its key until the server confirms it, so it
// survives a lost signal, a reload and a closed app, and never counts twice.
//
// A job: {kind, key, user, state, created, problem} and what its kind needs:
// `meal` {note, moment, small, large}, `question` {note, small, large}, `dish`
// {question, dish, factor, moment}. `state` is `draft` (not confirmed by the
// person yet, so something may still be missing), `waiting`, `sending` or
// `refused` (the server will not take it as it is). `problem` says why it waits. The pictures are kept as ArrayBuffers, which every Safari can
// store.

import { ApiError, Conflict, LoginNeeded, sendMeal, sendQuestion, session } from './api.js';
import { forgetJob, storeJob, storedJobs } from './device.js';
import { eat } from './eating.js';

const FIRST_PAUSE_MS = 3000;
const LONGEST_PAUSE_MS = 30_000;

const pictures = ({ small, large }) => (small ? [new Blob([small]), new Blob([large])] : []);
const DELIVERIES = {
  meal: (job) => sendMeal({ key: job.key, note: job.note, ...job.moment }, ...pictures(job)),
  question: (job) => sendQuestion({ key: job.key, note: job.note }, ...pictures(job)),
  dish: eat,
};

/** Tells `change`, `sent` (detail: {job, result}) and `logout`. */
export const queue = new EventTarget();
const tell = (type, detail) => queue.dispatchEvent(new CustomEvent(type, { detail }));

const jobs = new Map();
const loaded = storedJobs().then(
  (stored) => {
    // What was being sent when the page went away has to be sent again.
    for (const job of stored) jobs.set(job.key, { kind: 'meal', ...job, state: job.state === 'sending' ? 'waiting' : job.state });
  },
  () => {},
);

/** Whose jobs these are; the last known one also after the login ran out. */
let user = null;
let paused = true;
let sending = false;
let failures = 0;
let timer = 0;

/** From the oldest; a dish is small, so it does not wait for photos. */
const mine = (...states) => [...jobs.values()]
  .filter((job) => job.user === user && states.includes(job.state))
  .sort((a, b) => (b.kind === 'dish') - (a.kind === 'dish') || a.created - b.created);

/** Resolves when `unsent` knows also what was kept from the last time. */
export const ready = () => loaded;

/** What the person confirmed and the server did not yet. */
export const unsent = (...kinds) => mine('waiting', 'sending', 'refused').filter(({ kind }) => kinds.includes(kind));

/** How many {meals, questions} of this person wait in this phone. */
export async function countUnsent() {
  await loaded;
  const waiting = [...jobs.values()].filter((job) => job.state !== 'draft' && job.user === user);
  const questions = waiting.filter(({ kind }) => kind === 'question').length;
  return { meals: waiting.length - questions, questions };
}

export async function startSending(owner) {
  await loaded;
  user = owner;
  paused = false;
  sendNow();
}

/** The jobs stay, also those still being written, until somebody logs in. */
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
async function keep(job) {
  jobs.set(job.key, job);
  try {
    await storeJob(job);
    return true;
  } catch {
    return false;
  }
}

async function drop(key) {
  jobs.delete(key);
  // One that stays stored is sent again with the same key, which is harmless.
  await forgetJob(key).catch(() => {});
}

const fresh = () => ({ key: newKey(), user, created: Date.now(), problem: null });

/**
 * Keeps what is not confirmed yet, so that the phone cannot lose it. Returns
 * the draft; `draft` is the one to be replaced.
 */
export async function keepDraft(content, draft = null) {
  await loaded;
  const next = { ...(draft ?? fresh()), ...content, state: 'draft' };
  await keep(next);
  return next;
}

export async function leftDraft() {
  await loaded;
  return mine('draft')[0] ?? null;
}

export const dropDraft = (draft) => drop(draft.key);

/** For a logout: what was not confirmed does not wait for the next login. */
export async function dropDrafts() {
  await loaded;
  await Promise.all(mine('draft').map(dropDraft));
}

/**
 * Hands a job over for sending: `content` is its kind and what that needs,
 * `draft` what was kept before. Resolves to {key, safe}; not `safe` when
 * the phone could not store it.
 */
export async function send(content, draft = null) {
  await loaded;
  const job = { ...fresh(), small: null, large: null, ...draft, ...content, state: 'waiting', created: Date.now() };
  const safe = await keep(job);
  tell('change');
  sendNow();
  return { key: job.key, safe };
}

/** Resolves to false when it is too late, the server may be just taking it. */
export async function discard(key) {
  if (jobs.get(key)?.state === 'sending') return false;
  await drop(key);
  tell('change');
  return true;
}

/**
 * One that was refused may pass now, for example after a repair of the server,
 * or with `changes` in what it needs.
 */
export async function tryAgain(key, changes = {}) {
  const job = jobs.get(key);
  if (job?.state === 'refused') {
    Object.assign(job, changes, { state: 'waiting', problem: null });
    await keep(job);
    tell('change');
  }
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
      const next = mine('waiting').find((job) => !tried.has(job.key));
      if (!next) break;
      tried.add(next.key);
      if (await deliver(next)) continue;
      // What stopped this one holds the others too.
      for (const job of mine('waiting')) job.problem = next.problem;
      tell('change');
      break;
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
async function deliver(job) {
  job.state = 'sending';
  tell('change');
  const settle = (state, problem) => {
    Object.assign(job, { state, problem });
    tell('change');
  };
  try {
    const result = await DELIVERIES[job.kind](job);
    await drop(job.key);
    tell('sent', { job, result });
    return true;
  } catch (problem) {
    if (!(problem instanceof ApiError)) {
      settle('waiting', null);
      throw problem;
    }
    if (problem instanceof Conflict) {
      // It did arrive once, and was deleted or changed since.
      await drop(job.key);
      tell('change');
      return true;
    }
    const cause = problem.unreachable ? await refusal(job) : problem;
    if (cause instanceof LoginNeeded) {
      settle('waiting', null);
      tell('logout');
      return false;
    }
    if (cause && !cause.passing) {
      settle('refused', cause.message);
      await storeJob(job).catch(() => {});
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
async function refusal({ kind }) {
  const state = await session().catch(() => null);
  if (!state) return null;
  if (state.state !== 'in' || state.user.id !== user) return new LoginNeeded('Přihlášení vypršelo.', 401);
  if (!state.analyses.available && kind !== 'dish') return new ApiError('Rozbor není na serveru zapnutý.', 422);
  return null;
}

addEventListener('online', sendNow);
document.addEventListener('visibilitychange', () => { if (!document.hidden) sendNow(); });
