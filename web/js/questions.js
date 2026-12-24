// Questions "Můžu tohle?" as the server knows them. The phone remembers when
// each was asked (one may wait hours for a signal), whether its answer was
// seen, and the last few answers, to show them without a signal.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { queue } from './queue.js';

const ANSWERS_KEPT = 5;
const ASKED_KEPT = 60;

/** [{id, key, at, seen}] from the latest. */
let asked = [];
/** The server's questions, the one read last is the first. */
let answers = [];
/** When each was asked for the last time in this page: a verdict changes with the day. */
const read = new Map();

/** What the phone remembers from the last time. */
export function recall() {
  asked = remembered('asked') ?? [];
  answers = remembered('answers') ?? [];
}

export function forget() {
  asked = [];
  answers = [];
  read.clear();
  past = null;
}

function saveAsked(list) {
  asked = list.slice(0, ASKED_KEPT);
  remember('asked', asked);
}

function saveAnswers(list) {
  answers = list.slice(0, ANSWERS_KEPT);
  remember('answers', answers);
}

const know = (question) => saveAnswers([question, ...answers.filter(({ id }) => id !== question.id)]);

function unknow(id) {
  if (past) past = { ...past, list: past.list.filter((one) => one.id !== id) };
  saveAnswers(answers.filter((one) => one.id !== id));
  saveAsked(asked.filter((one) => one.id !== id));
}

/** Grows with every change of a dish made here. */
let changes = 0;

/** Changes one dish of a known question to what `changed` makes of it. */
function patchDish(id, position, changed) {
  changes += 1;
  const question = known(id);
  if (question) know({ ...question, dishes: question.dishes.map((dish) => (dish.position === position ? { ...dish, ...changed(dish) } : dish)) });
}

queue.addEventListener('gone', ({ detail: { job: { what, entry } } }) => {
  // One without a verdict of the whole dish keeps the old one until it is read again.
  if (what.kind === 'dish') patchDish(what.question.id, what.dish.position, ({ verdict }) => ({ entry_id: null, written: null, verdict: what.dish.verdict ?? verdict }));
  // An answer that was lost: the question may have been read in another way.
  if (what.kind === 'question' && !entry) saveAsked(asked.filter(({ key }) => key !== what.key));
});
queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.kind === 'dish') {
    const { id, portion, totals, verdict, after } = result;
    // `whole` is the verdict of the whole dish, for the way back.
    patchDish(job.question.id, job.dish.position, (dish) => ({ entry_id: id, written: { portion, totals }, verdict, after, whole: dish.verdict }));
  }
  if (job.kind !== 'question') return;
  saveAsked([{ id: result.id, key: job.key, at: job.created, seen: false }, ...asked.filter(({ id }) => id !== result.id)]);
  know(result);
});

export const isWaiting = ({ analysis }) => ['pending', 'running'].includes(analysis.state);

/** The number the server gave to the question sent with this key. */
export const idOf = (key) => asked.find((one) => one.key === key)?.id ?? null;
/** When it was asked, in milliseconds. */
export const askedAt = ({ id, created }) => asked.find((one) => one.id === id)?.at ?? created * 1000;

/** When its verdicts were asked for, undefined when they are only remembered. */
export const readAt = (id) => read.get(id);

export const known = (id) => answers.find((one) => one.id === id) ?? null;

/** The server gives this many at once. */
const PAGE = 20;
/** The history as far as it was read: {list, more} from the latest one, null before. */
let past = null;

/** {list, more}; without a signal before the first reading only the last answers. */
export const knownPast = () => past ?? { list: [...answers].sort((a, b) => b.id - a.id), more: false };

/** Reads the latest ones again; what was read of the older ones stays. */
export async function loadPast() {
  const fresh = await api.questions();
  const older = fresh.length === PAGE ? (past?.list ?? []).filter(({ id }) => id < fresh.at(-1).id) : [];
  past = { list: [...fresh, ...older], more: older.length > 0 ? past.more : fresh.length === PAGE };
}

export async function loadOlder() {
  const older = await api.questions(past.list.at(-1).id);
  past = { list: [...past.list, ...older], more: older.length === PAGE };
}

export async function load(id) {
  const before = changes;
  const at = Date.now();
  try {
    const question = await api.question(id);
    // Read before a dish was written or taken back, so it may miss it.
    if (before !== changes) return load(id);
    know(question);
    read.set(id, at);
    return question;
  } catch (problem) {
    if (problem.status === 404) unknow(id);
    throw problem;
  }
}

const open = () => asked.filter(({ seen }) => !seen).slice(0, ANSWERS_KEPT);

/** Asked in this phone and the answer not looked at yet. */
export const unseen = () => open().map(({ id }) => known(id)).filter(Boolean);

/** Reads them again: a verdict changes with the day, and another phone may have deleted some. */
export async function loadUnseen() {
  await Promise.all(open().map(({ id }) => load(id).catch((problem) => { if (problem.status !== 404) throw problem; })));
}

export function see(id) {
  if (asked.some((one) => one.id === id && !one.seen)) saveAsked(asked.map((one) => (one.id === id ? { ...one, seen: true } : one)));
}

export async function again(id, request) {
  const question = await api.askAgain(id, request);
  know(question);
  return question;
}

export async function remove(id) {
  await api.removeQuestion(id).catch((problem) => { if (problem.status !== 404) throw problem; });
  unknow(id);
}
