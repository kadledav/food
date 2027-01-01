// Things on their way to the server: meals, questions, scanned barcodes, chosen
// dishes, troubles, corrections, weights and what is taken back. Each is kept in the phone with
// its key until the server confirms it, so it survives a lost signal, a reload
// and a closed app, and never counts twice.
//
// A job: {kind, key, user, state, created, problem, tried, slow} and what its
// kind needs: `meal` {note, moment, small, large, more: the other photos of the
// same meal, each {small, large}}, `question` {note, small,
// large}, `scan` {barcode, from, moment, note, small, large, answer, about, waited,
// wish, typed},
// `dish` {question, dish, factor, moment}, `again` {source, title,
// totals, factor, food, flags, unknown, moment, others}, `trouble` {title, about, moment}, `mark`
// {entry, changes, marking, undone, moved}, `correct` {entry, sentence}, `fat` {entry,
// grams}: what the person adds to it, `amount` {entry, position, food, from, grams, portion}: so many
// `grams` were eaten of the food at that place, `from` [{grams, portion}] is what it may weigh until then, `note`
// {entry, note} for a meal that the server has already, `weight`
// {date, kg, sure, known, own}, `waist` {date, cm, known, own}, `food` {barcode, title, stored, former,
// content, typed}: the values of a product from its package, `table` {barcode,
// small, large, answer}: a photo of them, `recipe` {note, small, large, answer,
// typed, saving}: its text or photo, `photo` (only a draft, see `batch`), `takeback` {what, entry}: the job that
// is taken back, and its entry when it is known. `state` is `draft` (not confirmed by the
// person yet, so something may still be missing), `waiting`, `sending`,
// `refused` (the server will not take it as it is) or `answered` (a scan, a
// table or a recipe, which stay until the person decides what to do with them). `problem` says why it waits,
// `others` are entries that look like it but came from something else,
// `code` names a refusal (`gone`: what it needs was deleted, so another try is
// of no use), `instead` what the server has then, `tried` that the server may
// already have it, `slow` that it is being sent for too long, `kept` that the
// phone has stored it, `first` the note of a meal as it left the phone, `turn` grows each time it is kept,
// `absorbed` the keys of the drafts that it was put together from,
// `wasRefused` that it is a refused meal which the person is putting right,
// `outrun` that it did not get through, so the others go before it,
// `until` that a deletion starts only then and can be undone till that time. The pictures are ArrayBuffers, which every Safari can
// store. A draft of the kind `hand` {content} is never sent: its screen makes
// the entry with its key.

import { addFat, addNote, changeAmount, correct, mark } from './amending.js';
import { addTrouble, ApiError, Conflict, LoginNeeded, OtherUser, removeEntry, removeMade, removeTrouble, sendMeal, sendQuestion, sendRecipe, session } from './api.js';
import { forgetJob, forgetLeaving, replaceDrafts, storeJob, storeLeaving, storedJob, storedJobs, withLeft } from './device.js';
import { eat, eatAgain } from './eating.js';
import { now } from './format.js';
import { keepFood } from './keeping.js';
import { newKey } from './key.js';
import { lookUp } from './looking.js';
import { tidy } from './saved.js';
import { measure, weigh } from './weighing.js';

const FIRST_PAUSE_MS = 3000;
const LONGEST_PAUSE_MS = 30_000;
/** After this long the person may try again without waiting for the end. */
const SLOW_MS = 10_000;
/** What was being sent when the signal came back belongs to the old one. */
const FRESH_MS = 3000;
/** For so long after a meal was deleted it is only hidden, so that it can come back whole. */
const HOLD_MS = 7000;

/** The server does not take an older time of asking, then it is the time of sending. */
const OLDEST_ASKED_MS = 6.9 * 86_400_000;
const askedAt = ({ created }) => (Date.now() - created < OLDEST_ASKED_MS ? { asked: Math.floor(created / 1000) } : {});

const asBlobs = ({ small, large }) => ({ small: new Blob([small]), large: new Blob([large]) });
const pictures = ({ small, large, more = [] }) => (small ? { ...asBlobs({ small, large }), more: more.map(asBlobs) } : {});
/** How each kind is sent; `sending` {cancel, user} as in `api`. */
const DELIVERIES = {
  meal: (job, sending) => sendMeal({ key: job.key, note: job.note, ...job.moment }, pictures(job), sending),
  question: (job, sending) => sendQuestion({ key: job.key, note: job.note, ...askedAt(job) }, pictures(job), sending),
  table: ({ key, ...job }, sending) => sendQuestion({ key, note: '', reads: 'label' }, pictures(job), sending),
  recipe: (job, sending) => sendRecipe({ key: job.key, note: job.note }, pictures(job), sending),
  scan: ({ barcode, moment }, sending) => lookUp({ barcode, moment }, sending),
  dish: eat,
  again: eatAgain,
  trouble: ({ key, about, moment }, sending) => addTrouble({ key, ...moment, ...about }, sending),
  mark,
  correct,
  fat: addFat,
  amount: changeAmount,
  note: addNote,
  weight: weigh,
  waist: measure,
  food: keepFood,
  takeback: ({ key, what, entry }, sending) => (entry ? removeEntry(entry, sending) : what.trouble ? removeTrouble(what.trouble, sending) : removeMade(key, sending))
    .catch((problem) => { if (problem.status !== 404) throw problem; }),
};
/** The kinds that will be entries of the diary. */
export const MEAL_JOBS = ['meal', 'dish', 'again'];
/** The kinds that change what is in an entry. */
export const CHANGE_JOBS = ['correct', 'fat', 'amount', 'note'];
/** The kinds whose key the server does not know: changes of an entry, weights, foods, and what is only looked up. */
const KEYLESS = ['mark', ...CHANGE_JOBS, 'weight', 'waist', 'food', 'scan'];
/** The kinds that stay in the phone with their answer. */
const ANSWERED = ['scan', 'table', 'recipe'];
/**
 * What is sent one after another. Lanes do not wait for each other: an answer
 * does not wait for the photos of meals, and nothing at all for a slow photo.
 * A note may wait for the model.
 */
const LANES = [['food', 'takeback', 'dish', 'again', 'trouble', 'mark', 'correct', 'fat', 'amount', 'weight', 'waist'], ['scan'], ['question', 'table', 'recipe'], ['meal'], ['note']].map((kinds) => ({ kinds, busy: false, failures: 0, timer: 0 }));

/** The values of this product wait to get to the server. */
const isComing = (barcode) => onItsWay('food').some((food) => food.barcode === barcode);
/** What is about a product goes only after its values, so that the server knows it already. */
const isBehindFood = ({ kind, barcode, source }) => isComing(kind === 'scan' ? barcode : source?.item?.code);

/** Can this deletion still be undone? It has not started yet then. */
export const isHeld = ({ until = 0 }) => until > Date.now();
/** The deletion of the entry that `job` changes, which makes the change needless. */
const isLeavingWith = ({ kind, entry }) => kind !== 'takeback' && entry && unsent('takeback').some((job) => job.entry?.id === entry.id);
/** The weight that was changed before the note was written, which goes another way: a note says something else of a meal that somebody has changed. */
const isBehindAmount = ({ kind, entry, created }) => kind === 'note' && onItsWay('amount').some((job) => job.entry.id === entry.id && job.created <= created);
const isBehind = (job) => isHeld(job) || isLeavingWith(job) || isBehindFood(job) || isBehindAmount(job);

/**
 * Tells `change`, `handed` (detail: {job}, a new one), `sent` (detail: {job, result}), `gone` (detail: {job}, what
 * was taken back), `spared` (detail: {job}, an entry that was changed before it was deleted), `refused` (detail: {job}) and `logout`.
 */
export const queue = new EventTarget();
const tell = (type, detail) => queue.dispatchEvent(new CustomEvent(type, { detail }));

const jobs = new Map();
/** The requests that run: {since, stop} by the key of their job. */
const running = new Map();
const loaded = storedJobs().then(withLeft).then(
  // Older versions of the app did not write down whether it was tried.
  (stored) => {
    for (const job of stored) {
      // Versions 0.6 and 0.7 could make a deletion of no entry, which is refused for ever.
      if (job.kind === 'takeback' && job.entry && job.entry.id === undefined) forgetJob(job.key).catch(() => {});
      else jobs.set(job.key, { kind: 'meal', tried: true, ...job, kept: true, slow: false });
    }
    // The page was closed in between, so the way back is offered once more.
    for (const job of jobs.values()) if (job.until && !job.tried) job.until = Date.now() + HOLD_MS;
  },
  () => {},
);

/** Whose jobs these are; the last known one also after the login ran out. */
let user = null;
let paused = true;

/** From the oldest. */
const mine = (...states) => [...jobs.values()]
  .filter((job) => job.user === user && states.includes(job.state))
  .sort((a, b) => a.created - b.created);

/** Resolves when `unsent` knows also what was kept from the last time. */
export const ready = () => loaded;

/** What the person confirmed and the server did not yet. */
export const unsent = (...kinds) => mine('waiting', 'sending', 'refused').filter(({ kind }) => kinds.includes(kind));

/** The same of all kinds but these. */
export const unsentBut = (...kinds) => mine('waiting', 'sending', 'refused').filter(({ kind }) => !kinds.includes(kind));

/** Of these what gets to the server without the person: the rest was refused. */
export const onItsWay = (...kinds) => unsent(...kinds).filter(({ state }) => state !== 'refused');

/**
 * Meals of the day `date` that were eaten and the server gets only when the
 * person puts them right: refused ones, and those being put right, which are
 * scans or drafts meanwhile (`wasRefused`). `own` is the key of one to leave out.
 */
export const unsettled = (date, own = null) => [...jobs.values()].filter((job) => job.user === user && job.key !== own
  && (MEAL_JOBS.includes(job.kind) && job.state === 'refused' || job.wasRefused && (job.kind === 'scan' || job.state === 'draft'))
  // A form without a time is about now.
  && (job.moment?.date ?? now().date) === date);

/** What has its answer and waits for the person. */
export const answered = (...kinds) => mine('answered').filter(({ kind }) => kinds.includes(kind));

/** Is everything stored in the phone and nothing just being sent? Then the page may go away. */
export const atRest = () => [...jobs.values()].every(({ kept, state }) => kept && state !== 'sending');

/** Does nothing of this person wait in the phone, not even a draft? */
export const isEmpty = () => ![...jobs.values()].some((job) => job.user === user);

/** How many {meals, questions, scans, weights, others} of this person wait in this phone. */
export async function countUnsent() {
  await loaded;
  return {
    meals: unsent(...MEAL_JOBS).length, questions: unsent('question', 'table').length,
    scans: unsent('scan').length + answered('scan').length, weights: unsent('weight').length, others: unsent('trouble', 'mark', ...CHANGE_JOBS, 'waist', 'food', 'recipe').length,
  };
}

export async function startSending(owner) {
  // At once: what is drawn from now on is for this person.
  user = owner;
  paused = false;
  await loaded;
  tell('change');
  sendNow();
}

/** The jobs stay, also those still being written, until somebody logs in. */
export function stopSending() {
  paused = true;
  for (const lane of LANES) clearTimeout(lane.timer);
}

const stored = ({ slow, kept, ...job }) => ({ ...job, state: job.state === 'sending' ? 'waiting' : job.state });

/** The states in which the person still writes something. */
const WRITTEN = ['draft', 'answered'];

/** Is the page just going away? The database would not make it any more. */
let isLeaving = false;
addEventListener('pagehide', () => {
  isLeaving = true;
  // Nor what is just being stored, for which the last words of a form wait.
  for (const job of jobs.values()) if (!job.kept && WRITTEN.includes(job.state)) storeLeaving(stored(job));
});
addEventListener('pageshow', () => { isLeaving = false; });

/**
 * Resolves to false when the phone could not store it: then it lives only in
 * this page. The copy for a page that is going away exists only as long as
 * nothing else has happened to the job since: whatever is kept, sent or dropped
 * later forgets it at once, whether the database answers or not.
 */
async function keep(job) {
  const turn = Math.max(job.turn ?? 0, jobs.get(job.key)?.turn ?? 0) + 1;
  Object.assign(job, { kept: false, turn });
  jobs.set(job.key, job);
  for (const key of job.absorbed ?? []) jobs.delete(key);
  if (isLeaving && WRITTEN.includes(job.state)) storeLeaving(stored(job));
  else forgetLeaving(job.key);
  try {
    await storeJob(stored(job));
    job.kept = true;
    if (jobs.get(job.key)?.turn === turn) forgetLeaving(job.key);
    return true;
  } catch {
    return false;
  }
}

async function drop(key) {
  const job = jobs.get(key);
  // Nothing of it is to be stored any more, also when the page goes away now.
  if (job) job.kept = true;
  // One that stays stored is sent again with the same key, which is harmless.
  await forgetJob(key, job?.absorbed).catch(() => {});
  // Unless it was revised meanwhile.
  if (jobs.get(key) === job) jobs.delete(key);
}

/**
 * Stores what has changed in a job that is stored already. It may be dropped meanwhile, and would be back after the
 * next start; what has come in its place under the same key stays.
 */
async function storeAgain(job) {
  await storeJob(stored(job)).catch(() => {});
  if (!jobs.has(job.key)) await forgetJob(job.key).catch(() => {});
}

const fresh = () => ({ key: newKey(), user, created: Date.now(), problem: null, tried: false, slow: false });

/**
 * Keeps what is not confirmed yet, so that the phone cannot lose it. Returns
 * the draft; `draft` is the one to be replaced.
 */
export async function keepDraft(content, draft = null) {
  await loaded;
  const next = { ...(draft ?? fresh()), ...content, state: 'draft' };
  await keep(next);
  // Until now it was on the day, or not counted on another one.
  if (draft && (draft.state !== 'draft' || (next.wasRefused && next.moment?.date !== draft.moment?.date))) tell('change');
  return next;
}

/** The oldest one of these kinds. */
export async function leftDraft(...kinds) {
  await loaded;
  return mine('draft').find(({ kind }) => kinds.includes(kind)) ?? null;
}

/** All of one kind. */
export async function leftDrafts(kind) {
  await loaded;
  return mine('draft').filter((job) => job.kind === kind);
}

/**
 * Puts `job` in the place of these drafts, all at once or not at all: resolves to
 * null when another tab has sent or dropped one of them, which this one then
 * forgets too. Otherwise to {safe}; not `safe` when the phone could not store it.
 */
async function takePlace(drafts, job) {
  // This page itself may have sent or dropped one since it was drawn.
  const areDrafts = () => drafts.every(({ key }) => jobs.get(key)?.state === 'draft');
  if (!areDrafts()) return null;
  const inPhone = drafts.filter(({ kept }) => kept).map(({ key }) => key);
  // What only this page has nobody else could send.
  if (inPhone.length === 0) return { safe: await keep(job) };
  job.turn = Math.max(...drafts.map(({ turn = 0 }) => turn)) + 1;
  let safe = true;
  try {
    if (!await replaceDrafts(inPhone, stored(job))) {
      const found = await Promise.all(inPhone.map(storedJob));
      inPhone.forEach((key, index) => { if (found[index]?.state !== 'draft' && jobs.get(key)?.state === 'draft') jobs.delete(key); });
      return null;
    }
  } catch {
    if (!areDrafts()) return null;
    safe = false;
  }
  for (const { key } of drafts) jobs.delete(key);
  jobs.set(job.key, Object.assign(job, { kept: safe }));
  return { safe };
}

/** Changes a draft; to false when it is a draft no more. */
export async function changeDraft(draft, content) {
  await loaded;
  return await takePlace([draft], { ...draft, ...content }) !== null;
}

/**
 * Hands over one job made of these drafts, under the key of the first one.
 * Resolves to {safe} as `send` does, or to null when one is a draft no more;
 * then nothing was handed over and `leftDrafts` knows which are left.
 */
export async function sendDrafts(content, drafts) {
  await loaded;
  const [first, ...others] = drafts;
  const job = { ...first, ...content, absorbed: others.map(({ key }) => key), state: 'waiting', created: Date.now() };
  const taken = await takePlace(drafts, job);
  if (taken) handOver(job);
  return taken;
}

/** One that was sent meanwhile, also by another tab, stays. */
export async function dropDraft(draft) {
  const job = jobs.get(draft.key);
  if (job && job.state !== 'draft') return;
  // Nothing of it is to be stored any more, also when the page goes away now.
  if (job) job.kept = true;
  forgetLeaving(draft.key);
  await replaceDrafts([draft.key]).catch(() => {});
  if (jobs.get(draft.key) === job) jobs.delete(draft.key);
  // Until now it was a meal that is not counted.
  if (job?.wasRefused) tell('change');
}

function handOver(job) {
  tell('handed', { job });
  tell('change');
  sendNow({ kind: job.kind });
}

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
  handOver(job);
  return { key: job.key, safe };
}

/**
 * Takes back a job that was not confirmed. One that the server may already
 * have is taken back there too, as soon as there is a signal. Only one without
 * a key there may stay done: a change of an entry, which then shows it with its
 * own way back, and a weight.
 */
export async function discard(key) {
  const job = jobs.get(key);
  if (!job) return;
  if (job.tried && !KEYLESS.includes(job.kind)) {
    const { small, large, more, ...what } = stored(job);
    await keep({ ...fresh(), key, kind: 'takeback', absorbed: job.absorbed, what, entry: null, state: 'waiting' });
    running.get(key)?.stop();
  } else {
    await drop(key);
    running.get(key)?.stop();
  }
  tell('change');
  sendNow({ kind: 'takeback' });
}

/** Puts a discarded job where it was; `job` is what it was like. */
export async function bringBack(job) {
  await keep({ ...job, state: job.state === 'sending' ? 'waiting' : job.state });
  tell('change');
  sendNow({ kind: job.kind });
}

/** Takes back an entry of the diary; `what` is the job that made it. */
export async function takeBack(entry, what) {
  await send({ kind: 'takeback', what, entry });
}

/**
 * Deletes an entry of the diary, though not at once: until then `keepEntry`
 * takes the deletion back and nothing has happened. With a `revision` in
 * `entry` it spares what was changed meanwhile. Resolves to false when the
 * phone could not store it.
 */
export async function deleteEntry(entry, what) {
  const { safe } = await send({ kind: 'takeback', what, entry, until: Date.now() + HOLD_MS });
  return safe;
}

/** Deletes what the job `key` makes, wherever it is by now; `what` is the job, for when only the server has it. */
export async function unmake(key, what) {
  const job = jobs.get(key);
  // It is being deleted already.
  if (job?.kind === 'takeback') return;
  if (job) await discard(key);
  else await send({ key, kind: 'takeback', what: { ...what, key, tried: true }, entry: null });
}

/** Something else was written instead of the meal of the job `key`, `id` is of its entry when the server has it. */
export async function replaceMeal({ key, id, title, moment }) {
  if (id !== null) await deleteEntry({ id, revision: null }, { kind: 'meal', title, moment });
  else await unmake(key, { kind: 'meal', title, moment });
}

/** Resolves to false when it is too late. */
export async function keepEntry(key) {
  const job = jobs.get(key);
  if (!job || job.tried) return false;
  await drop(key);
  tell('change');
  // What waited behind the deletion.
  sendNow();
  return true;
}

/**
 * One that was refused may pass now, for example after a repair of the server,
 * or with `changes` in what it needs. One that is being sent starts again.
 */
export async function tryAgain(key, changes = {}) {
  const job = jobs.get(key);
  if (job?.state === 'refused') {
    Object.assign(job, changes, { state: 'waiting', problem: null, code: null });
    await keep(job);
    tell('change');
  }
  running.get(key)?.stop();
  sendNow({ asked: true });
}

/** Without waiting for the next planned try; only the lane of `kind`, if any. `asked`: see `pass`. */
function sendNow({ kind = null, asked = false } = {}) {
  for (const lane of LANES) {
    if (kind !== null && !lane.kinds.includes(kind)) continue;
    lane.failures = 0;
    pass(lane, asked);
  }
}

/** Starts again what is on its way for longer than `age`: its connection is probably gone. */
function wake(age) {
  for (const { since, stop } of running.values()) if (Date.now() - since > age) stop();
  sendNow();
}

/** Changes what is not being sent right now. Resolves to false when it is too late. */
export async function amend(key, changes) {
  const job = jobs.get(key);
  if (!job || job.state === 'sending') return false;
  Object.assign(job, changes);
  await keep(job);
  tell('change');
  return true;
}

/** The entries of the meals sent from this page, by the keys of their jobs. */
const made = new Map();
/** The number of the entry that the job `key` has made, null while the server has not confirmed it. */
export const entryOf = (key) => made.get(key) ?? null;

/**
 * Gives a meal another note before the server has confirmed it, also one that it
 * refused. What is just being sent is not stopped: the note goes after it.
 * Resolves to false when it is not here any more, or is just being deleted here:
 * then it has its entry, see `entryOf`, or it was taken back.
 */
export async function noteMeal(key, note) {
  const job = jobs.get(key);
  if (job?.kind !== 'meal' || made.has(key)) return false;
  Object.assign(job, { note, isNoted: true });
  await keep(job);
  tell('change');
  return true;
}

/** Sends the note after the meal when the server has it with another one. */
async function sendLateNote({ note }, { id, analysis }) {
  if (tidy(note) !== (analysis?.note ?? '')) await send({ kind: 'note', entry: { id }, note, mode: 'estimate' });
}

/**
 * Gives a job other content, whatever it is doing. One that is being sent goes
 * again after that ends, so the later wish always comes to the server later.
 * Resolves to false when the phone could not store it.
 */
export async function revise(key, changes) {
  const job = { ...jobs.get(key), ...changes, state: 'waiting', problem: null, code: null, slow: false };
  const safe = await keep(job);
  tell('change');
  sendNow({ kind: job.kind });
  return safe;
}

/** `asked` tries also when the phone says that it has no signal. */
async function pass(lane, asked = false) {
  if (lane.busy || paused) return;
  lane.busy = true;
  clearTimeout(lane.timer);
  const waiting = () => mine('waiting').filter(({ kind }) => lane.kinds.includes(kind))
    .sort((a, b) => Boolean(a.outrun) - Boolean(b.outrun));
  const tried = new Set();
  try {
    for (;;) {
      const next = waiting().find((job) => !tried.has(job) && !isBehind(job));
      if (!next || paused) break;
      // What has never left the phone can still be dropped for good.
      const outcome = navigator.onLine || next.tried || asked ? await deliver(next) : unreachable(next);
      if (outcome === 'stopped') continue;
      tried.add(next);
      if (outcome === 'done') continue;
      // What stopped this one holds the others too.
      for (const job of waiting()) if (!isHeld(job)) job.problem = next.problem;
      tell('change');
      break;
    }
  } finally {
    lane.busy = false;
  }
  if (paused) return;
  const [held, due] = [true, false].map((which) => waiting().filter((job) => isHeld(job) === which));
  if (due.length > 0) {
    lane.timer = setTimeout(pass, Math.min(FIRST_PAUSE_MS * 2 ** lane.failures, LONGEST_PAUSE_MS), lane);
    lane.failures += 1;
  }
  for (const { until } of held) setTimeout(sendNow, until - Date.now() + 1, { kind: 'takeback' });
}

/** The entry `id` is of a job that is done, so none of the others has made it. */
async function disown(id) {
  const others = unsent(...MEAL_JOBS);
  for (const job of others) job.others = [...job.others ?? [], id];
  await Promise.all(others.filter(({ kept }) => kept).map(storeAgain));
}

const NO_SIGNAL = 'Čeká na signál, odešle se samo.';
function unreachable(job) {
  job.problem = NO_SIGNAL;
  return 'held';
}

/** What another tab made of the job: null when it is gone, the same one when it cannot be read. */
async function latest(job) {
  const kept = await storedJob(job.key).catch(() => job);
  return kept ? { ...job, kind: kept.kind, ...(kept.kind !== job.kind && kept) } : null;
}

/**
 * Resolves to `done`, to `held` when it makes no sense to try the next one
 * now, or to `stopped` when it is to be tried again at once.
 */
async function deliver(job) {
  // Before it is sent, not after: the page may go away in between.
  const known = job.kept ? await latest(job) : job;
  const isReplaced = () => jobs.get(job.key) !== job;
  if (isReplaced()) return 'done';
  // Somebody else has logged in meanwhile.
  if (job.user !== user) return 'done';
  if (!known || known.kind !== job.kind) {
    if (known) jobs.set(job.key, { ...known, state: 'waiting' });
    else jobs.delete(job.key);
    tell('change');
    return 'done';
  }
  const canceller = new AbortController();
  let stopped = false;
  const stop = () => {
    stopped = true;
    canceller.abort();
  };
  Object.assign(job, { state: 'sending', tried: true }, job.kind === 'meal' && { first: job.first ?? job.note });
  running.set(job.key, { since: Date.now(), stop });
  tell('change');
  const slow = setTimeout(() => {
    job.slow = true;
    tell('change');
  }, SLOW_MS);
  const settle = (state, problem, code = null, instead = null) => {
    Object.assign(job, { state, problem, code, instead });
    tell('change');
  };
  try {
    await storeAgain(job);
    if (stopped) throw new ApiError('Odesílání se přerušilo.');
    const result = await DELIVERIES[job.kind](job, { cancel: canceller.signal, user: job.user });
    // It was taken back meanwhile, so what was made is going to be deleted.
    if (isReplaced()) return 'done';
    // At once: all below takes a while, and the person may be writing a note for it.
    if (MEAL_JOBS.includes(job.kind)) made.set(job.key, result.id);
    if (ANSWERED.includes(job.kind)) {
      Object.assign(job, { state: 'answered', answer: result, waited: job.waited === true || job.problem !== null, problem: null });
      await keep(job);
    } else {
      // Before the meal is dropped, so that no moment without both is kept.
      const { note } = job;
      if (job.kind === 'meal') await sendLateNote(job, result);
      if (isReplaced()) return 'done';
      await drop(job.key);
      if (job.note !== note) await sendLateNote(job, result);
    }
    if (job.kind === 'takeback') {
      if (job.entry) await Promise.all(unsent('mark', ...CHANGE_JOBS).filter(({ entry }) => entry.id === job.entry.id).map(({ key }) => drop(key)));
      tell('gone', { job });
    }
    else {
      if (MEAL_JOBS.includes(job.kind)) await disown(result.id);
      tell('sent', { job, result });
    }
    tell('change');
    return 'done';
  } catch (problem) {
    if (isReplaced()) return 'done';
    if (!(problem instanceof ApiError)) {
      // A mistake of the page; it must not hold the jobs behind it.
      console.error(problem);
      settle('waiting', 'V\u00a0aplikaci nastala chyba, zkusí se to znovu.');
      return 'done';
    }
    if (stopped && problem.unreachable) {
      settle('waiting', job.problem);
      return 'stopped';
    }
    if (problem.code === 'entry_changed') {
      await drop(job.key);
      tell('spared', { job });
      tell('change');
      return 'done';
    }
    if (problem instanceof Conflict && problem.code === null) {
      // It did arrive once, and was deleted since.
      await drop(job.key);
      tell('change');
      return 'done';
    }
    const { isReached, cause } = problem.unreachable ? await refusal(job) : { isReached: true, cause: problem };
    if (isReplaced()) return 'done';
    if (cause instanceof LoginNeeded) {
      settle('waiting', null);
      if (job.user !== user) return 'done';
      tell('logout');
      return 'held';
    }
    if (cause && !cause.passing) {
      settle('refused', cause.message, cause.code ?? (cause.status === 404 ? 'gone' : null), cause.stored);
      tell('refused', { job });
      await storeAgain(job);
      return 'done';
    }
    settle('waiting', cause ? cause.message : NO_SIGNAL);
    if (job.kind === 'meal' && problem.unreachable && isReached) {
      // The server answers, only this one takes too long: smaller ones may get through meanwhile.
      job.outrun = true;
      await storeAgain(job);
      return 'done';
    }
    return problem.unreachable ? 'held' : 'done';
  } finally {
    clearTimeout(slow);
    job.slow = false;
    if (running.get(job.key)?.stop === stop) running.delete(job.key);
    // Its code can be looked up now.
    if (job.kind === 'food' && !isComing(job.barcode)) sendNow({ kind: 'scan' });
    if (job.kind === 'amount' && unsent('note').length > 0) sendNow({ kind: 'note' });
  }
}

/**
 * A refusal that comes before the whole picture was read looks like a lost
 * connection. The session tells what really happened: whether the server is
 * reached at all, and the `cause`, null when it was the connection.
 */
async function refusal({ kind, user: whose }) {
  const state = await session().catch((problem) => (problem instanceof OtherUser ? problem : null));
  const because = (cause) => ({ isReached: state !== null, cause });
  if (!state || state instanceof OtherUser) return because(state);
  if (state.state !== 'in' || state.user.id !== whose) return because(new LoginNeeded('Přihlášení vypršelo.', 401));
  if (!state.analyses.available && ['meal', 'question', 'table', 'recipe'].includes(kind)) return because(new ApiError('Rozbor není na serveru zapnutý.', 422));
  return because(null);
}

addEventListener('online', () => wake(FRESH_MS));
document.addEventListener('visibilitychange', () => { if (!document.hidden) wake(SLOW_MS); });
