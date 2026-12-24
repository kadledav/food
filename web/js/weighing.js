// Brings a weight to the server. There is one a day, and one that waited in
// the phone must not quietly replace what another device wrote meanwhile.

import * as api from './api.js';

/** The server keeps tenths. */
const isSame = (one, other) => (one === null || other === null ? one === other : Math.abs(one - other) < 0.051);

/**
 * Stores the weight of a day, `kg` null deletes it. `known` is the one that it
 * replaces, null for none. When the server has another one, but it is among
 * `own`, it is only an earlier wish of this person that came late: it is
 * replaced too. `sure`: right although unusual.
 */
export async function weigh({ date, kg, sure, known = null, own = [] }, sending) {
  let replaced = known;
  // Each of them may still come between two tries.
  for (let tries = own.length; ; tries -= 1) {
    try {
      return await (kg === null ? api.removeWeight(date, replaced, sending) : api.saveWeight(date, { kg, sure, known: replaced }, sending));
    } catch (problem) {
      const { code, stored } = problem;
      if (code !== 'weight_changed' || tries <= 0 || !own.some((one) => isSame(one, stored))) throw problem;
      replaced = stored;
    }
  }
}
