// Writes a dish chosen in a question into the diary. Safe to repeat.

import * as api from './api.js';
import { rememberPortion, scaled } from './portion.js';

/**
 * `question` is {id, revision}, `dish` the chosen one as it was shown, `factor`
 * the part of its portion. Resolves to the entry. Its portion may be another
 * one: the dish was already written from another phone.
 */
export async function eat({ key, question, dish, factor, moment }, cancel) {
  const { title, flags, position, items } = dish;
  const entry = await api.eatDish(question.id, position, { key, revision: question.revision, portion: factor, ...moment }, cancel)
    .catch((problem) => {
      if (problem.status !== 404 && !(problem instanceof api.Conflict)) throw problem;
      // The question was deleted or analysed again meanwhile. What was chosen
      // from the older answer is still what was eaten. The key is the same, so
      // the server gives back what an earlier try has written.
      return api.addEntry({ key, title, flags, portion: factor, items: scaled(items, factor), ...moment }, cancel);
    });
  rememberPortion(entry, dish);
  return entry;
}
