// Brings a number of a day, a weight or a waist, to the server. There is one a
// day, and one that waited in the phone must not quietly replace what another
// device wrote meanwhile.

import * as api from './api.js';

/** The server keeps tenths. */
const isSame = (one, other) => (one === null || other === null ? one === other : Math.abs(one - other) < 0.051);

/**
 * `store(replaced)` sends it as the one after `replaced`: first after `known`,
 * null for none. When the server has another one, which it refuses with `code`,
 * but it is among `own`, it is only an earlier wish of this person that came
 * late: it is replaced too.
 */
async function bring({ known = null, own = [] }, code, store) {
  let replaced = known;
  // Each of them may still come between two tries.
  for (let tries = own.length; ; tries -= 1) {
    try {
      return await store(replaced);
    } catch (problem) {
      if (problem.code !== code || tries <= 0 || !own.some((one) => isSame(one, problem.stored))) throw problem;
      replaced = problem.stored;
    }
  }
}

/** Stores the weight of a day, `kg` null deletes it. `sure`: right although unusual. */
export const weigh = ({ date, kg, sure, ...job }, sending) => bring(job, 'weight_changed', (known) =>
  (kg === null ? api.removeWeight(date, known, sending) : api.saveWeight(date, { kg, sure, known }, sending)));

/** The same with a waist. */
export const measure = ({ date, cm, sure, ...job }, sending) => bring(job, 'waist_changed', (known) =>
  (cm === null ? api.removeWaist(date, known, sending) : api.saveWaist(date, { cm, sure, known }, sending)));
