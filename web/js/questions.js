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

/** What the phone remembers from the last time. */
export function recall() {
  asked = remembered('asked') ?? [];
  answers = remembered('answers') ?? [];
}

export function forget() {
  asked = [];
  answers = [];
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
  saveAnswers(answers.filter((one) => one.id !== id));
  saveAsked(asked.filter((one) => one.id !== id));
}

queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.kind !== 'question') return;
  saveAsked([{ id: result.id, key: job.key, at: job.created, seen: false }, ...asked.filter(({ id }) => id !== result.id)]);
  know(result);
});

export const isWaiting = ({ analysis }) => ['pending', 'running'].includes(analysis.state);

/** The number the server gave to the question sent with this key. */
export const idOf = (key) => asked.find((one) => one.key === key)?.id ?? null;
/** When it was asked, in milliseconds. */
export const askedAt = ({ id, created }) => asked.find((one) => one.id === id)?.at ?? created * 1000;

export const known = (id) => answers.find((one) => one.id === id) ?? null;
/** For a history without a signal. */
export const allKnown = () => [...answers].sort((a, b) => b.id - a.id);

export async function load(id) {
  try {
    const question = await api.question(id);
    know(question);
    return question;
  } catch (problem) {
    if (problem.status === 404) unknow(id);
    throw problem;
  }
}

const open = () => asked.filter(({ seen }) => !seen).slice(0, ANSWERS_KEPT);

/** Asked in this phone and the answer not looked at yet. */
export const unseen = () => open().map(({ id }) => known(id)).filter(Boolean);

/** Reads again those that may have got an answer. */
export async function loadUnseen() {
  for (const { id } of open()) {
    const last = known(id);
    if (last && !isWaiting(last)) continue;
    await load(id).catch((problem) => { if (problem.status !== 404) throw problem; });
  }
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
  await api.removeQuestion(id);
  unknow(id);
}
