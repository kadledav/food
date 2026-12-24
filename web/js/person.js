// The profile of the person as the server knows it: the diet, the goal, the
// target. Kept in the phone, because the screens speak according to it.

import * as api from './api.js';
import { remember, remembered } from './device.js';

let known = null;
let asked = false;

export function recall() {
  known = remembered('profile');
  asked = false;
}

export function forget() {
  known = null;
  asked = false;
}

function know(state) {
  known = state;
  asked = true;
  remember('profile', state);
  return state;
}

/** {revision, profile, target, weight_kg}, null before the first answer. */
export const person = () => known;

export const loadPerson = async () => know(await api.profile());
/** Asks only once, for screens that are drawn again and again. */
export const meetPerson = async () => (asked ? known : loadPerson());
/** `profile` is all of it, with the change. */
export const savePerson = async (profile) => know(await api.saveProfile(known.revision, profile));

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
  }
}

export const onDiet = () => known?.profile.diet.enabled ?? false;
/** Is losing weight the second thing to watch? */
export const isLosing = () => known?.profile.goal === 'lose' && known.target !== null;
