// Changes what the diary already has. All of it is safe to repeat: the result
// of an earlier try is recognised, never made twice.

import * as api from './api.js';
import { holds, orGone } from './saved.js';

/**
 * Corrects a meal by a sentence. `entry` is {id, revision, correction} as it
 * was shown, with the sentence of the correction before. Resolves to the entry,
 * undefined when it is not there any more.
 */
export async function correct({ entry: { id, revision, correction }, sentence }, sending) {
  try {
    return await api.analyseAgain(id, { revision, correction: sentence }, sending);
  } catch (problem) {
    if (!(problem instanceof api.Conflict)) return orGone(problem);
    const present = await api.entry(id, sending).catch(orGone);
    // An earlier try got through. Browsers repeat a request also by themselves.
    if (!present || (present.analysis?.correction === sentence && correction !== sentence)) return present;
    // The sentence was about something else than what is there now, or nobody can tell.
    throw new api.ApiError('Jídlo se mezitím změnilo. Podívej se na něj a pošli opravu znovu.', 422);
  }
}

/**
 * Takes back the last correction of the entry as it was shown. When the answer
 * got lost, the entry itself tells whether it is done. Resolves to its new state.
 */
export async function takeCorrectionBack({ id, revision, before_correction: before }) {
  try {
    return await api.undoCorrection(id, revision);
  } catch (problem) {
    if (!problem.unreachable && !(problem instanceof api.Conflict)) throw problem;
    const present = await api.entry(id).catch(() => { throw problem; });
    if (present.revision !== revision && !present.before_correction && holds(present, before)) return present;
    throw problem;
  }
}

/**
 * Makes the trouble of a meal such as the person wants it. `changes` are only
 * what was said in this phone, null takes the trouble back. `marking` is the
 * key of the request that makes it, `undone` are those that were taken back
 * and may still be on their way. Resolves to the trouble, if there is one.
 */
export async function mark({ entry: { id }, changes, marking, undone }, sending) {
  const settle = async () => {
    for (const key of undone) await api.removeMade(key, sending);
    if (!changes) {
      const { trouble } = await api.entry(id, sending);
      return trouble && api.removeTrouble(trouble.id, sending);
    }
    const there = await api.markEntry(id, { key: marking, ...changes }, sending);
    if (Object.entries(changes).every(([name, value]) => there[name] === value)) return there;
    const { revision, strength, hours, note } = there;
    return api.changeTrouble(there.id, { revision, strength, hours, note, ...changes }, sending);
  };
  return settle()
    // Another phone was just doing something with it.
    .catch((problem) => { if (![404, 409].includes(problem.status)) throw problem; return settle(); })
    .catch(orGone);
}
