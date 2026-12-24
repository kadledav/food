// Writes a dish chosen in a question into the diary. Safe to repeat.

import * as api from './api.js';
import { rememberPortion, scaled } from './portion.js';

/**
 * `question` is {id, revision}, `dish` the chosen one as it was shown, `factor`
 * the part of its portion. Resolves to the entry.
 */
export async function eat({ key, question, dish, factor, moment }) {
  const { title, flags } = dish;
  const food = { title, flags, portion: factor, items: scaled(dish.items, factor) };
  let entry;
  try {
    entry = await api.eatDish(question.id, dish.position, { revision: question.revision, ...moment });
    // A later revision: an earlier try has done the rest, only its answer was lost.
    if (factor === 1 || entry.revision > 1) return entry;
  } catch (problem) {
    if (problem.status !== 404 && !(problem instanceof api.Conflict)) throw problem;
    // The question was deleted or analysed again meanwhile. What was chosen
    // from the older answer is still what was eaten.
  }
  if (entry) {
    const { id, revision, date, time, meal } = entry;
    entry = await api.changeEntry(id, { revision, date, time, meal, ...food });
  } else entry = await api.addEntry({ key, ...moment, ...food });
  rememberPortion(entry, dish);
  return entry;
}
