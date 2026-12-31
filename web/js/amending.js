// Changes what the diary already has. All of it is safe to repeat: the result
// of an earlier try is recognised, never made twice.

import { isSoMuch, reweighed, wholeItem } from './amounts.js';
import * as api from './api.js';
import { rewrite } from './eating.js';
import { fatItem } from './fat-item.js';
import { portionOf, rememberPortion, scaled } from './portion.js';
import { holds, orGone } from './saved.js';

/** Between two looks whether the model is ready with a meal, and for how long to look. */
const LOOK_MS = 1000;
const PATIENCE_MS = 25_000;

/**
 * Says more about a meal that was given to the model, as soon as it does not
 * work on it. `mode` is what the person was told that the note does: `estimate`,
 * `anew`, which may replace also the changes of the person, or `correction`. A
 * job of an older version has none, and only the last one can do no harm. The
 * server knows the note by its `key`. Resolves to the entry, undefined when it
 * is not there any more.
 */
export async function addNote({ key, entry: { id }, note, mode = 'correction' }, sending) {
  const until = Date.now() + PATIENCE_MS;
  while (Date.now() < until) {
    const present = await api.entry(id, sending).catch(orGone);
    if (!present) return present;
    const { state, correction } = present.analysis ?? {};
    if (state !== 'running' && !(state === 'pending' && (correction || mode === 'correction'))) {
      // It may have just moved on, then it is worth waiting for again.
      const noted = await api.noteEntry(id, { key, mode, note }, sending).catch((problem) => { if (!(problem instanceof api.Conflict)) throw problem; });
      if (noted) return noted;
    }
    await new Promise((resolve) => { setTimeout(resolve, LOOK_MS); });
  }
  throw new api.ApiError('Jídlo se ještě počítá, poznámka se přidá potom.', 503);
}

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

/** So often another change may get in the way of one. */
const TRIES = 3;

/**
 * So many `grams` of added fat in a whole portion, null for none, whatever was
 * there before. Resolves to the entry, undefined when it is not there any more.
 */
export async function addFat({ entry: { id }, grams }, sending) {
  for (let tries = 0; tries < TRIES; tries += 1) {
    const present = await api.entry(id, sending).catch(orGone);
    if (!present || (present.added_fat?.grams ?? null) === grams) return present;
    // Its answer would come over it.
    if (['pending', 'running'].includes(present.analysis?.state)) break;
    const fresh = await api.setAddedFat(id, { revision: present.revision, grams }, sending)
      .catch((problem) => { if (!(problem instanceof api.Conflict)) throw problem; });
    if (fresh) {
      const others = portionOf(present).items.filter(({ added }) => !added);
      rememberPortion(fresh, { items: grams === null ? others : [...others, fatItem(grams)] });
      return fresh;
    }
  }
  throw new api.ApiError('Jídlo se ještě počítá, tuk se přidá potom.', 503);
}

/**
 * Another weight of the food at `position`, `grams` of the whole portion. `from`
 * is what the person saw there and `sent` what an earlier try may have made of
 * it. With anything else there now it is refused: the change was about another
 * food, or somebody has weighed it since. Resolves to the entry, undefined when
 * it is not there any more.
 */
export async function changeAmount({ entry: { id }, position, name, from, sent, grams }, sending) {
  for (let tries = 0; tries < TRIES; tries += 1) {
    const present = await api.entry(id, sending).catch(orGone);
    if (!present) return present;
    // To write over it would throw the estimate away.
    if (['pending', 'running'].includes(present.analysis?.state)) break;
    const item = wholeItem(present, position);
    const weighs = (weight) => isSoMuch(present, item.grams, weight);
    if (item?.name !== name || ![from, grams, ...sent].some(weighs)) throw new api.ApiError('Jídlo se mezitím změnilo. Podívej se na něj a\u00a0uprav množství znovu.', 422);
    if (weighs(grams)) return present;
    const { date, time, meal, title, flags, portion } = present;
    const items = reweighed(present, position, grams);
    const fresh = await rewrite(present, { date, time, meal, title, flags, items: scaled(items, portion) }, sending)
      .catch((problem) => { if (!(problem instanceof api.Conflict)) throw problem; });
    if (fresh) {
      rememberPortion(fresh, { items });
      return fresh;
    }
  }
  throw new api.ApiError('Jídlo se ještě počítá, množství se změní potom.', 503);
}

/**
 * Takes back the last correction or new estimate of the entry as it was shown. When the answer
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

/** Two troubles of one meal: the stronger one holds, and what was written at both. The same again changes nothing. */
export function together(there, other) {
  const [main, less] = (other.strength ?? 0) > (there.strength ?? 0) ? [other, there] : [there, other];
  const [first, second] = [there.note ?? '', other.note ?? ''];
  const note = first.includes(second) ? first : second.includes(first) ? second : `${first}; ${second}`;
  return { strength: main.strength ?? null, hours: main.hours ?? less.hours ?? null, note };
}

/**
 * Makes the trouble of a meal such as the person wants it. `changes` are only
 * what was said in this phone, null takes the trouble back. `marking` is the
 * key of the request that makes it, `undone` are those that were taken back
 * and may still be on their way. `moved` are numbers of troubles without a meal
 * that become a part of this one: what the meal has already is kept with them,
 * and they go away only once it has them. Resolves to the trouble, if there is one.
 */
export async function mark({ entry: { id }, changes, marking, undone, moved = [] }, sending) {
  const settle = async () => {
    for (const key of undone) await api.removeMade(key, sending);
    if (!changes) {
      const { trouble } = await api.entry(id, sending);
      return trouble && api.removeTrouble(trouble.id, sending);
    }
    const there = await api.markEntry(id, { key: marking, ...changes }, sending);
    const wanted = moved.length > 0 ? together(there, changes) : changes;
    if (Object.entries(wanted).every(([name, value]) => there[name] === value)) return there;
    const { revision, strength, hours, note } = there;
    return api.changeTrouble(there.id, { revision, strength, hours, note, ...wanted }, sending);
  };
  const made = await settle()
    // Another phone was just doing something with it.
    .catch((problem) => { if (![404, 409].includes(problem.status)) throw problem; return settle(); })
    .catch(orGone);
  // Without the meal they stay as they were.
  if (made && changes) for (const one of moved) await api.removeTrouble(one, sending).catch(orGone);
  return made;
}
