// Barcodes that were read and are not written down yet. Each is a job of the
// queue: it is looked up as soon as there is a signal and stays in the phone,
// with its photo if it has one, until the person writes it or throws it away.

import { lookUp } from './looking.js';
import { amend, answered, discard, keepDraft, revise, send, unsent } from './queue.js';
import { writeAgain } from './written.js';

/** Answers that another try may change. */
const PASSING = ['busy', 'unavailable'];

/** From the oldest: jobs of the kind `scan`. */
export const scans = () => [...unsent('scan'), ...answered('scan')].sort((a, b) => a.created - b.created);
export const scanOf = (key) => scans().find((job) => job.key === key) ?? null;

/** What to call it: the product, or its digits until it is known. */
export const scanName = ({ barcode, answer }) => answer?.product?.name ?? `Kód ${barcode}`;

/**
 * `moment` is when it is eaten, `from` the kind of the capture it came from
 * (`meal` or `question`), `draft` that capture with its photo. Resolves as `send`.
 */
export const startScan = ({ barcode, moment, from = 'meal', note = '' }, draft = null) => send({ kind: 'scan', barcode, moment, from, note, answer: null, offered: null, waited: false, tried: false }, draft);

/** What was written stands for something else by now: it is to be decided again. */
export async function reopen(key) {
  const job = unsent('again').find((one) => one.key === key && one.code === 'other_product');
  if (job) await startScan(job, job);
}

/** Asks about the same code once more, for example after it was saved as an own food. */
export const lookAgain = (key) => revise(key, { answer: null, offered: null });

/** What the server says about another amount, moment or other flags; nothing is changed by it. */
export const judge = ({ barcode, moment }, { amount, flags }, cancel) => lookUp({ barcode, moment, amount, flags }, cancel);
export const keepAnswer = ({ key, offered, answer }, fresh) => amend(key, { answer: fresh, offered: offered ?? answer.amount });
/** One that is just being looked up is looked up again. */
export const moveScan = ({ key, state }, moment) => (state === 'answered' ? amend(key, { moment }) : revise(key, { moment }));

/**
 * Writes `item` down; `flags` are what the person said, undefined when nothing.
 * Taken back, the photo it came from is there again. Resolves as `writeAgain`.
 */
export function writeScan(job, { item, flags, moment }) {
  const { kcal, protein, carbs, fat, fat_high, fiber } = item;
  return writeAgain({ source: { item }, title: item.name, totals: { kcal, protein, carbs, fat, fat_high, fiber }, flags, moment }, job, job.small ? () => photographed({ ...job, moment }) : undefined);
}
/** The photo of what was written as a product, as a new draft: the key belongs to what was written. */
const photographed = ({ from, barcode, moment, note, small, large }) => keepDraft({ kind: from, barcode, moment, note, small, large });

/** Back to the photo: it is a draft again, for the usual analysis. */
export const toCapture = (job) => keepDraft({ kind: job.from, answer: null, problem: null, tried: false }, job);

export const forgetScan = ({ key }) => discard(key);

/** Does it stay when the person leaves it? Only what costs nothing to do again does not. */
export const isKept = ({ state, small, waited, answer }) => state !== 'answered' || Boolean(small) || waited || PASSING.includes(answer.state);
/** The person has left without writing. */
export async function leaveScan(key) {
  const job = scanOf(key);
  if (job && !isKept(job)) await discard(key);
}
