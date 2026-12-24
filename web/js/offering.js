// Is there anything to offer for the next meal of today? Only that, the meals
// themselves are on their own screen.

import { suggestions } from './api.js';
import { MEALS } from './format.js';

/** Further than this is not the next meal any more. */
const MOST_KINDS = 3;
const hasSome = ({ missing, suggestions: found }) => missing === 0 && found.length > 0;

/**
 * The kind of the next meal for which some usual one fits, else null: many
 * people have no usual snack, then it is the lunch. `eaten` are the kinds that
 * today has already.
 */
export async function nextOffer(eaten) {
  const present = await suggestions();
  const kinds = MEALS.map(([kind]) => kind);
  const next = kinds.slice(kinds.indexOf(present.meal)).filter((kind) => !eaten.includes(kind)).slice(0, MOST_KINDS);
  for (const kind of next) {
    if (hasSome(kind === present.meal ? present : await suggestions(kind))) return kind;
  }
  return null;
}
