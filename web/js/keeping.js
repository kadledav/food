// Saves an own food, so that it is safe to repeat. Foods have no key: what an
// earlier try has made is known by what it says.

import * as api from './api.js';
import { Changed, holds, pick, saveOver } from './saved.js';
import { named } from './format.js';
import { addFood, changeFood, readFoods } from './repertoire.js';

/** Tells the forms and the queue that saving once more goes over `stored`. */
const OVER = 'changed';

const plain = (name) => name.trim().toLowerCase();
const hasCodeOf = (food, { codes = [] }) => food.codes.some((code) => codes.includes(code));
const hasNameOf = (food, { name }) => plain(food.name) === plain(name);

/** Why a new one was refused: another food of `all` has its code or its name. */
function taken(all, content, { message }) {
  const byCode = all.find((one) => hasCodeOf(one, content));
  if (byCode) return new Changed(byCode, { code: OVER, message: `Tenhle kód už má potravina ${named(byCode.name)}. Když uložíš znovu, přepíše se.` });
  const byName = all.find((one) => hasNameOf(one, content));
  if (byName) return new Changed(byName, { code: OVER, message: `Potravinu ${named(byName.name)} už máš. Změň název, nebo ulož znovu a přepíše se.` });
  return new api.ApiError(message, 409, 'taken');
}

/**
 * Over which food `content` goes after `clash` was in the way of the last try:
 * not over that one when the person has given it another name since.
 */
export const goesOver = (stored, clash, content) => (clash && (clash.id === stored?.id || hasCodeOf(clash, content) || hasNameOf(clash, content)) ? clash : stored);

/** Puts the content over a food that is there. */
async function change({ id, revision }, content, sending) {
  try {
    return await saveOver({
      revision,
      sent: content,
      save: () => changeFood(id, { revision, ...content }, sending),
      load: async () => pick(await readFoods(sending), id, 'Tahle potravina už neexistuje.'),
    });
  } catch (problem) {
    if (problem instanceof Changed) throw new Changed(problem.stored, { code: OVER });
    if (!(problem instanceof api.Conflict)) throw problem;
    // Another food has the name or the code, and this one must not become it.
    throw new api.ApiError(problem.message, problem.status, 'taken');
  }
}

/**
 * Saves `content` {name, per_100, unit, flags, codes} over the food `stored`,
 * null for a new one. `former` are contents that were sent before and nobody
 * knows whether they arrived: then that food is changed, never a second one
 * made. Resolves to the food; throws `Changed` when another one is in the way,
 * and the next try may go over it.
 */
export async function keepFood({ stored, former = [], content }, sending) {
  if (stored) {
    // The person wants it to be there, also when it was deleted meanwhile.
    return change(stored, content, sending).catch((problem) => {
      if (problem.status !== 404) throw problem;
      return keepFood({ stored: null, content }, sending);
    });
  }
  if (former.length > 0) {
    const earlier = (await readFoods(sending)).find((one) => former.some((sent) => holds(one, sent)));
    if (earlier) return change(earlier, content, sending);
  }
  try {
    return await addFood(content, sending);
  } catch (problem) {
    if (!(problem instanceof api.Conflict)) throw problem;
    const all = await readFoods(sending);
    const same = all.find((one) => holds(one, content));
    if (same) return same;
    throw taken(all, content, problem);
  }
}
