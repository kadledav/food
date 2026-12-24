// Writing down the weight, from any screen. It always goes through the queue,
// one request after another: so the last one that was entered is the last one
// that comes to the server.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { confirmed, h, notice, sheet } from './dom.js';
import { amount, field, form, numberOf } from './form.js';
import { kilograms, now, number } from './format.js';
import { loadPerson, person } from './person.js';
import { discard, queue, revise, send, tryAgain, unsent } from './queue.js';

/** So long the person waits for the server, then the weight waits alone. */
const PATIENCE_MS = 5000;

const unlessPassing = (problem) => { if (!(problem instanceof api.ApiError) || !problem.passing) throw problem; };

/**
 * What the person can answer when the server did not take a weight, by `code`
 * of the job: `ask` in a dialog, `yes` on the button, and what that changes.
 */
const QUESTIONS = {
  unusual_weight: ({ kg }) => ({ ask: `Opravdu ${kilograms(kg)}?`, yes: 'Ano, uložit', no: 'Opravit', agreed: { sure: true } }),
  weight_changed: ({ kg, instead }) => ({
    ask: kg === null ? 'Přesto ji smazat?' : `${instead === null ? 'Uložit' : 'Přepsat na'} ${kilograms(kg)}?`,
    yes: kg === null ? 'Ano, smazat' : instead === null ? 'Ano, uložit' : 'Ano, přepsat', no: 'Nechat', agreed: { known: instead },
  }),
};
const questionOf = (job) => QUESTIONS[job.code]?.(job) ?? null;

/** Weighings that wait in this phone: {key, date, kg, state, problem, code} of each, `kg` null for a deletion. */
export const unsentWeights = () => unsent('weight');
/** Those that wait for a word of the person. */
export const doubtfulWeights = () => unsentWeights().filter(({ state }) => state === 'refused');
export const dropWeight = (key) => discard(key);
/** What to call the button that sends a refused one again; null when that would end the same. */
export const againWords = (job) => questionOf(job)?.yes ?? null;
export const resendWeight = (job) => tryAgain(job.key, questionOf(job)?.agreed);

/**
 * What was entered in this phone, by the day: the stored weight and all after
 * it. One of these may come to the server late, which is no news.
 */
const MOST_DAYS = 30;
const enteredOn = (date) => remembered('weighed')?.[date] ?? [];
function noteEntered(date, weights) {
  const others = Object.entries(remembered('weighed') ?? {}).filter(([one]) => one !== date).slice(1 - MOST_DAYS);
  remember('weighed', Object.fromEntries([...others, [date, weights]]));
}

queue.addEventListener('sent', ({ detail: { job } }) => {
  if (job.kind !== 'weight') return;
  noteEntered(job.date, [job.kg]);
  // The target follows from the weight. Without an answer the old one stays till the next time.
  loadPerson().catch(unlessPassing);
});

/** Hands it over; one of the same day that still waits becomes this one. Resolves to its key. */
async function handOver(date, content) {
  const [waiting] = unsentWeights().filter((job) => job.date === date);
  if (!waiting) return (await send({ kind: 'weight', date, ...content })).key;
  // An earlier request may still get there.
  await revise(waiting.key, content);
  return waiting.key;
}

/** Resolves to `stored`, `waiting`, or to the job when the server did not take it. */
function outcome(key) {
  const done = new AbortController();
  const { signal } = done;
  return new Promise((resolve) => {
    const look = () => {
      const job = unsentWeights().find((one) => one.key === key);
      if (!job) resolve('stored');
      else if (job.state === 'refused') resolve(job);
      else if (job.problem) resolve('waiting');
    };
    queue.addEventListener('change', look, { signal });
    queue.addEventListener('logout', () => resolve('waiting'), { signal });
    setTimeout(resolve, PATIENCE_MS, 'waiting');
    look();
  }).finally(() => done.abort());
}

/**
 * Stores it, `kg` null deletes it. A doubtful one is stored only when the
 * person confirms it. Without a signal it waits in the phone. `known` is the
 * weight of that day that is being corrected, `seen` others that the person
 * knows about. Resolves to `stored`, `waiting` or `refused`.
 */
export async function storeWeight(date, kg, { known = null, seen = [] } = {}) {
  if (kg !== null && !Number.isFinite(kg)) throw new api.ApiError('Váhu zadej v kilogramech, třeba 65,4.', 422);
  const entered = enteredOn(date);
  noteEntered(date, [...entered, kg]);
  const own = [...entered, ...seen];
  let content = { kg, sure: false, known, own };
  for (;;) {
    const result = await outcome(await handOver(date, content));
    if (typeof result === 'string') return result;
    // The question is asked here, so it does not wait anywhere else.
    await dropWeight(result.key);
    const question = questionOf(result);
    if (!question) throw new api.ApiError(result.problem, 422);
    if (!await confirmed(question.ask, result.problem, question.yes, question.no)) return 'refused';
    content = { ...content, ...question.agreed };
  }
}

/** Resolves to true when something changed. `stored` {date, kg} is one to correct; the server does not have it when `isRefused`. */
export async function askWeight(stored = null, isRefused = false) {
  let changed = false;
  const last = person()?.weight_kg ?? null;
  const kg = amount('weight', stored?.kg, { required: true, autofocus: true, placeholder: last ? `naposledy ${number(last)}` : 'třeba 65,4' });
  const date = h('input', { type: 'date', id: 'weight-date', value: stored?.date ?? now().date, max: now().date, min: '2000-01-01', required: true, disabled: stored !== null });
  await sheet(stored ? 'Opravit váhu' : 'Zapsat váhu', (close) => {
    const store = async (value, done, later) => {
      const result = await storeWeight(date.value, value, { known: isRefused ? null : stored?.kg ?? null, seen: last === null ? [] : [last] });
      if (result === 'refused') return;
      changed = true;
      close();
      notice(result === 'stored' ? done : later);
    };
    return [
      form({ button: 'Uložit', onsubmit: () => store(numberOf(kg.value), 'Váha je zapsaná.', 'Váha čeká v telefonu, odešle se sama.') },
        h('div', { class: 'pair' }, field('Váha (kg)', kg), field('Den', date))),
      stored && h('button', { type: 'button', class: 'danger', onclick: () => store(null, 'Váha je smazaná.', 'Váha se smaže, až bude signál.') }, 'Smazat'),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ].filter(Boolean);
  });
  return changed;
}
