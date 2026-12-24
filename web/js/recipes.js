// Recipes read from a text or a photo: sent by the queue and kept in the phone,
// with what the person has changed in them, until they are saved among the own
// meals or thrown away.

import * as api from './api.js';
import { asStored } from './eating.js';
import { brief } from './format.js';
import { newKey } from './key.js';
import { reduced } from './picture.js';
import { amend, answered, discard, queue, send, unsent } from './queue.js';
import { learnMeal } from './repertoire.js';
import { holds } from './saved.js';

/** From the oldest one. */
export const recipes = () => [...unsent('recipe'), ...answered('recipe')].sort((a, b) => a.created - b.created);
export const recipeOf = (key) => recipes().find((job) => job.key === key) ?? null;

const isRead = ({ analysis }) => !['pending', 'running'].includes(analysis.state);
const hasFood = ({ items, unknown }) => items.length > 0 || unknown.length > 0;

/**
 * How far it is: {state, message, code, slow}. `state` is `waiting` (for the
 * signal), `reading`, `failed` or `read`. `message` of a read one says why
 * another reading of it brought nothing.
 */
export function recipeState({ state, problem, code, answer, slow }) {
  if (state === 'refused') return { state: 'failed', message: problem, code, slow: false };
  if (state !== 'answered') return { state: problem ? 'waiting' : 'reading', message: problem, code: null, slow };
  if (!isRead(answer)) return { state: 'reading', message: null, code: null, slow: false };
  const failure = answer.analysis.state === 'failed' ? answer.analysis.failure : null;
  return { state: hasFood(answer) ? 'read' : 'failed', message: failure?.message ?? null, code: failure?.code ?? null, slow: false };
}

export const recipeName = ({ typed, answer, note }) => typed?.title || answer?.title || brief(note) || 'Recept z\u00a0fotky';

/** Hands a recipe over for reading, `file` is its photo; `draft` as in `send`. Resolves as `send`. */
export async function readRecipe({ note, file = null }, draft = null) {
  const { small, large } = file ? await reduced(file) : {};
  const pictures = small ? { small: await small.arrayBuffer(), large: await large.arrayBuffer() } : {};
  return send({ kind: 'recipe', note, typed: null, saving: newKey(), ...pictures }, draft);
}

/** What the person has changed in it so far, for `typed`. */
export const keepChanges = (key, typed) => amend(key, { typed });

/** Another reading, with another `note` if there is one: it replaces also what was changed here. */
export async function readAgain(key, { note, precise }) {
  const { answer } = recipeOf(key);
  const request = { revision: answer.revision, precise, ...(note !== undefined && { note }) };
  await amend(key, { answer: await api.readRecipeAgain(answer.id, request), typed: null, ...(note !== undefined && { note }) });
}

/** Asks how far the server is. Resolves to whether it still reads something. */
export async function followRecipes() {
  for (const { key, answer } of answered('recipe')) {
    if (isRead(answer)) continue;
    try {
      const fresh = await api.recipe(answer.id);
      if (fresh.revision !== answer.revision || fresh.analysis.state !== answer.analysis.state) await amend(key, { answer: fresh });
    } catch (problem) {
      if (problem.status !== 404) throw problem;
      await discard(key);
    }
  }
  return answered('recipe').some(({ answer }) => !isRead(answer));
}

/** The server forgets it too, with its photo. A meal that was made of it stays. */
export const throwRecipe = (key) => discard(key);

/** Makes an own meal of it. `content` is as the person has confirmed it. Resolves to the meal. */
export async function saveRecipe(key, content) {
  const { saving, answer: { id } } = recipeOf(key);
  let meal;
  try {
    meal = await api.saveMeal({ key: saving, draft_id: id, ...content });
  } catch (problem) {
    if (!(problem instanceof api.Conflict)) throw problem;
    // Saved already from another phone, else the name is taken.
    const made = (await api.recipe(id)).meal_id;
    meal = made !== null && (await api.meals()).find((one) => one.id === made);
    if (!meal) throw problem;
  }
  // An earlier try got there, with what was filled in at that time.
  if (!holds(meal, asStored(content))) meal = await api.changeMeal(meal.id, { revision: meal.revision, ...content });
  learnMeal(meal);
  await throwRecipe(key);
  return meal;
}

// The picture is at the server now.
queue.addEventListener('sent', ({ detail: { job } }) => { if (job.kind === 'recipe') amend(job.key, { small: null, large: null }); });
