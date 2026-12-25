// The profile of the person as the server knows it: the diet, the goal, the
// target. Kept in the phone, because the screens speak according to it.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { lastTime } from './last.js';
import { Changed, saveOver } from './saved.js';

let known = null;
let asked = false;
/** When the server was asked for what is known, -Infinity when it is only remembered. */
let learnt = -Infinity;
export const learntAt = () => learnt;
/** When the diet, the goal or the target was changed here the last time: what was judged before went by the old one. */
const changed = lastTime(-Infinity);
export const changedAt = changed.at;

export function recall() {
  known = remembered('profile');
  asked = false;
  learnt = -Infinity;
}

export function forget() {
  known = null;
  asked = false;
  learnt = -Infinity;
}

function know(state, at = Date.now()) {
  known = state;
  learnt = at;
  asked = true;
  remember('profile', state);
  return state;
}

/** {revision, profile, target, weight_kg}, null before the first answer. */
export const person = () => known;

export async function loadPerson() {
  const at = Date.now();
  const state = await api.profile();
  // Asked before the last change was saved.
  return known && state.revision < known.revision ? known : know(state, at);
}
/** Asks only once, for screens that are drawn again and again. */
export const meetPerson = async () => (asked ? known : loadPerson());
/**
 * `changes` are the parts of the profile to be rewritten. When somebody changed
 * it meanwhile, it throws `Changed`, and the next try is over the new state.
 */
export async function changePerson(changes) {
  const { revision, profile } = known;
  try {
    return know(await saveOver({
      revision,
      sent: { profile: changes },
      save: () => api.saveProfile(revision, { ...profile, ...changes }),
      load: api.profile,
    }));
  } catch (problem) {
    if (problem instanceof Changed) know(problem.stored);
    throw problem;
  } finally {
    // Also without an answer: it may have been saved.
    changed.note();
  }
}

/**
 * Takes the proposed energy; when the answer was lost, the profile tells
 * whether it is done. The server checks that the proposal still holds, so a
 * profile changed elsewhere is no reason to ask again.
 */
export async function acceptEnergy(kcal) {
  try {
    return know(await api.acceptEnergy(known.revision, kcal));
  } catch (problem) {
    if (!problem.unreachable && !(problem instanceof api.Conflict)) throw problem;
    if ((await loadPerson()).target?.kcal === kcal) return known;
    if (problem.unreachable) throw problem;
    return know(await api.acceptEnergy(known.revision, kcal));
  } finally {
    changed.note();
  }
}

/** Makes keeping `kg` the goal. When the answer was lost, the profile tells whether it is done. */
export async function acceptKeeping(kg) {
  try {
    return know(await api.acceptKeeping(known.revision, kg));
  } catch (problem) {
    if (!problem.unreachable && !(problem instanceof api.Conflict)) throw problem;
    if ((await loadPerson()).profile.goal === 'keep') return known;
    if (problem.unreachable) throw problem;
    return know(await api.acceptKeeping(known.revision, kg));
  } finally {
    changed.note();
  }
}

/** {meal, day} in grams of fat, null when it is not watched. */
export const fatLimits = () => (known?.profile.diet.enabled ? known.profile.diet.limits : null);
export const onDiet = () => known?.profile.diet.enabled ?? false;
/** Is losing weight the second thing to watch? */
export const isLosing = () => known?.profile.goal === 'lose' && known.target !== null;
