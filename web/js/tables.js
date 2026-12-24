// Photos of the nutrition table of a product: sent for reading by the queue and
// kept in the phone with what was read, until the person has checked it.

import * as api from './api.js';
import { reduced } from './picture.js';
import { amend, answered, discard, queue, send, unsent } from './queue.js';

const all = () => [...unsent('table'), ...answered('table')];
/** The latest photo of this product, a job of the queue; null when there is none. */
const tableOf = (barcode) => all().filter((job) => job.barcode === barcode).sort((a, b) => b.created - a.created)[0] ?? null;

const isRead = ({ analysis }) => !['pending', 'running'].includes(analysis.state);

/**
 * How far the photo of this product is: null without one, else {state, message,
 * code, values}. `state` is `waiting` (for the signal), `reading`, `failed`
 * or `read`; then `values` are {name, unit, per_100, missing, doubts}, unknown ones null.
 */
export function tableState(barcode) {
  const job = tableOf(barcode);
  if (!job) return null;
  const { state, problem, code, answer, slow } = job;
  if (state === 'refused') return { state: 'failed', message: problem, code };
  if (state !== 'answered') return { state: problem ? 'waiting' : 'reading', slow };
  if (!isRead(answer)) return { state: 'reading', slow: false };
  if (!answer.label) return { state: 'failed', message: answer.analysis.failure?.message ?? 'Tabulku se nepodařilo přečíst.', code: answer.analysis.failure?.code };
  return { state: 'read', values: answer.label };
}

/** The checked, rewritten or unwanted one; the server forgets it too. */
export async function forgetTable(barcode) {
  for (const job of all()) if (job.barcode === barcode) await discard(job.key);
}

/** Hands the photo over instead of an older one. Resolves as `send`. */
export async function readTable(barcode, file) {
  const { small, large } = await reduced(file);
  const pictures = { small: await small.arrayBuffer(), large: await large.arrayBuffer() };
  await forgetTable(barcode);
  return send({ kind: 'table', barcode, ...pictures });
}

/** Another try with the same photo. */
export async function readAgain(barcode) {
  const { key, answer } = tableOf(barcode);
  await amend(key, { answer: await api.askAgain(answer.id, { revision: answer.revision }) });
}

/** Asks how far the server is. Resolves to whether it still reads something. */
export async function followTables() {
  for (const { key, answer } of answered('table')) {
    if (isRead(answer)) continue;
    try {
      const fresh = await api.question(answer.id);
      if (fresh.revision !== answer.revision || fresh.analysis.state !== answer.analysis.state) await amend(key, { answer: fresh });
    } catch (problem) {
      if (problem.status !== 404) throw problem;
      await discard(key);
    }
  }
  return answered('table').some(({ answer }) => !isRead(answer));
}

// The pictures are at the server now.
queue.addEventListener('sent', ({ detail: { job } }) => { if (job.kind === 'table') amend(job.key, { small: null, large: null }); });
