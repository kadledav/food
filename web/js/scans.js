// Barcodes that were read and are not written down yet. Each is a job of the
// queue: it is looked up as soon as there is a signal and stays in the phone,
// with its photo if it has one, until the person writes it or throws it away.

import { printed } from './format.js';
import { lookUp } from './looking.js';
import { isRewritten, ownAnswer } from './packages.js';
import { amend, answered, bringBack, discard, keepDraft, queue, replaceMeal, revise, send, unsent } from './queue.js';
import { forgetTable, tableState } from './tables.js';
import { noteThrown, writeAgain } from './written.js';

/** Answers that another try may change. */
const PASSING = ['busy', 'unavailable'];

/** From the oldest: jobs of the kind `scan`. */
export const scans = () => [...unsent('scan'), ...answered('scan')].sort((a, b) => a.created - b.created);
export const scanOf = (key) => scans().find((job) => job.key === key) ?? null;

/** What the server has said about the product so far, null when nothing. */
const aboutOf = (scan) => scan?.answer?.product ?? scan?.about ?? null;

/**
 * What is known about the product: the answer of the server, or what the phone
 * knows until then (`own`). The values from the package that the server does not
 * have yet come before what it said without them. Null when nobody knows.
 */
export const answerOf = (scan) => (scan.state === 'answered' && !isRewritten(scan.barcode) ? scan.answer : ownAnswer(scan.barcode, aboutOf(scan)) ?? scan.answer);

/** What to call it: the product; until it is known, what the person has tapped, or its digits. */
export const scanName = (scan) => answerOf(scan)?.product?.name ?? scan.called ?? `Kód ${printed(scan.barcode)}`;

/**
 * `moment` is when it is eaten, `from` the kind of the capture it came from
 * (`meal` or `question`), `draft` that capture with its photo, `wish` {amount,
 * flags} what the person has chosen already, `replaces` {key, id, title, moment}
 * the meal that goes once the product is written, `wasRefused` as in the queue, `called` the name under which the person
 * has found it. Resolves as `send`.
 */
export const startScan = ({ barcode, moment, from = 'meal', note = '', wish = null, waited = false, replaces = null, wasRefused = false, called = null }, draft = null) => send({
  kind: 'scan', called, barcode, moment, from, note, wish, replaces, typed: null, answer: null, offered: null, waited, tried: false, wasRefused: wasRefused || Boolean(draft?.wasRefused),
}, draft);

/** A product that the server did not write, for example because its code stands for something else by now: it is to be decided again. */
export async function reopen(key) {
  const job = unsent('again').find((one) => one.key === key && one.state === 'refused' && one.source.item);
  // It was written once, so leaving the screen must not lose it.
  if (job) await startScan({ ...job, waited: true, wasRefused: true, wish: { amount: job.source.item.grams, flags: job.flags } }, job);
}

/** Asks about the same code once more, for example after it was saved as an own food. What is known `about` the product stays until then. */
export const lookAgain = (key) => revise(key, { answer: null, offered: null, typed: null, about: aboutOf(scanOf(key)) });
// What was said about the product before its values were there does not hold.
queue.addEventListener('sent', ({ detail: { job } }) => {
  if (job.kind === 'food') for (const { key, barcode } of answered('scan')) if (barcode === job.barcode) lookAgain(key);
});
/** What the person has chosen, {amount, flags}. */
export const keepWish = (key, wish) => amend(key, { wish });
/** What is written in the form of its package so far, null when nothing. */
export const keepTyped = (key, typed) => amend(key, { typed });

/** What the server says about another amount, moment or other flags; nothing is changed by it. */
export const judge = ({ barcode, moment }, { amount, flags }, sending) => lookUp({ barcode, moment, amount, flags }, sending);
export const keepAnswer = ({ key, offered, answer }, fresh) => amend(key, { answer: fresh, offered: offered ?? answer.amount });
/** One that is just being looked up is looked up again. */
export const moveScan = ({ key, state }, moment) => (state === 'answered' ? amend(key, { moment }) : revise(key, { moment }));

/**
 * Writes `item` down; `flags` are what the person said, undefined when nothing.
 * Taken back, the photo it came from is there again. Resolves as `writeAgain`.
 */
export async function writeScan(job, { item, flags, moment }) {
  const { kcal, protein, carbs, fat, fat_high, fiber } = item;
  const safe = await writeAgain({ source: { item }, title: item.name, totals: { kcal, protein, carbs, fat, fat_high, fiber }, flags, moment }, job, job.small ? () => photographed({ ...job, moment }) : undefined);
  // Only now, so that who leaves the product still has the photo.
  if (job.replaces) await replaceMeal(job.replaces);
  return safe;
}
/** The photo of what was written as a product, as a new draft: the key belongs to what was written. */
const photographed = ({ from, barcode, moment, note, small, large, taken }) => keepDraft({ kind: from, barcode, moment, note, small, large, taken });

/** Back to the photo: it is a draft again, for the usual analysis. */
export const toCapture = (job) => keepDraft({ kind: job.from, answer: null, problem: null, tried: false }, job);

export async function forgetScan({ key }) {
  const job = scanOf(key);
  await discard(key);
  if (job) await forgetTable(job.barcode);
}
/** The person does not want it; for a moment there is a way back, with its photo. */
export async function throwScan(job) {
  await forgetScan(job);
  noteThrown({ title: scanName(job), date: job.moment.date, restore: () => bringBack(job) });
}

/** Does it stay when the person leaves it? Only what costs nothing to do again does not. */
export const isKept = ({ barcode, state, small, waited, typed, answer }) => state !== 'answered' || tableState(barcode) !== null || Boolean(small) || waited || Boolean(typed) || PASSING.includes(answer.state);
/** The scan that was opened from another screen than the day and its address, until the person leaves it. */
let opened = null;
/** `back` is where the way back leads from it now; from the day it leads to the day again. */
export const openedFrom = (key, back) => { opened = { key, back }; };
/** null when it leads to the day. */
export const wayBack = (key) => (opened?.key === key ? opened.back : null);

/** The person has left without writing. */
export async function leaveScan(key) {
  if (opened?.key === key) opened = null;
  const job = scanOf(key);
  if (job && !isKept(job)) await discard(key);
}
