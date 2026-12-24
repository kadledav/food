// Was it saved, or not? An answer that got lost leaves the page with an old
// revision, so the next try is refused although nobody else changed anything.

import { ApiError, Conflict } from './api.js';

/** The server rounds: energy to whole numbers, the rest to tenths. */
const near = (name, one, other, isRough) => {
  const digit = name === 'kcal' ? 0.51 : 0.051;
  return Math.abs(one - other) <= (isRough ? 4 * digit + 0.02 * other : digit);
};
const isList = (value) => Array.isArray(value);
/** The server tidies the spaces. */
export const tidy = (value) => (typeof value === 'string' ? value.trim().replace(/\s+/g, ' ') : value);

/**
 * Does `there` say everything that `sent` does? It may say more, for example
 * sums. What `isRough` was counted from rounded numbers, the server counts it
 * from the exact ones.
 */
export function holds(there, sent, name = null, isRough = false) {
  if (sent === null || sent === undefined) return there === null || there === undefined;
  if (there === null || there === undefined) return false;
  if (typeof sent === 'number') return typeof there === 'number' && near(name, there, sent, isRough);
  if (typeof sent !== 'object') return tidy(there) === tidy(sent);
  if (isList(sent) !== isList(there)) return false;
  if (!isList(sent)) {
    const { isRough: rough = false, ...what } = sent;
    return Object.entries(what).every(([key, value]) => holds(there[key], value, key, rough && key !== 'grams'));
  }
  if (sent.length !== there.length) return false;
  // A list of words has no order.
  if (sent.every((one) => typeof one === 'string')) return sent.every((one) => there.includes(one));
  return sent.every((one, index) => holds(there[index], one));
}

/** Somebody else changed it: `stored` is how it is now, over which the next try may save. */
export class Changed extends Conflict {
  constructor(stored, { message = 'Mezitím se to změnilo jinde. Když uložíš znovu, bude platit to, co je tady.', code = null } = {}) {
    super(message, 409, code, stored);
  }
}

/**
 * Saves `sent` over the state with `revision` by `save()`. When that is refused,
 * `load()` gives what is stored: what holds `sent` was saved by an earlier try.
 * Resolves to the stored state, throws `Changed` when it is another one.
 */
export async function saveOver({ revision, sent, save, load }) {
  try {
    return await save();
  } catch (problem) {
    if (!(problem instanceof Conflict)) throw problem;
    const stored = await load();
    // Refused for something else, for example a name that is taken.
    if (stored.revision === revision) throw problem;
    if (holds(stored, sent)) return stored;
    throw new Changed(stored);
  }
}

/** From a list, for `load`; `gone` is what to say when it is not there. */
export function pick(list, id, gone) {
  const found = list.find((one) => one.id === id);
  if (!found) throw new ApiError(gone, 404);
  return found;
}

/** For a removal: what is gone already is removed. */
export const orGone = (problem) => { if (problem.status !== 404) throw problem; };
