// Is there anything to offer for the next meal of today? Only that, the meals
// themselves are on their own screen.

import { suggestions } from './api.js';
import { MEALS } from './format.js';

const hasSome = ({ missing, suggestions: found }) => missing === 0 && found.length > 0;

/** The kind of the next meal when some usual one fits, else null. `eaten` are the kinds that today has already. */
export async function nextOffer(eaten) {
  const present = await suggestions();
  if (!eaten.includes(present.meal)) return hasSome(present) ? present.meal : null;
  const kinds = MEALS.map(([kind]) => kind);
  const next = kinds.slice(kinds.indexOf(present.meal) + 1).find((kind) => !eaten.includes(kind));
  return next && hasSome(await suggestions(next)) ? next : null;
}
