// Writes food that is known already into the diary, without the model. All of
// it is safe to repeat.

import * as api from './api.js';
import { isSame, portionOf, rememberPortion, scaled } from './portion.js';

/**
 * A dish of a question. `question` is {id, revision}, `dish` the chosen one as
 * it was shown, `factor` the part of its portion. Resolves to the entry. Its portion may be another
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

/**
 * Something eaten before: `source` is {meal} of the own meals or {entry} of the
 * diary, by their numbers. `factor` is its portion, null as it was.
 */
export async function eatAgain({ key, source, factor, moment }, cancel) {
  const entry = source.meal
    ? await api.eatMeal(source.meal, { key, ...moment, portion: factor ?? 1 }, cancel)
    : await api.copyEntry(source.entry, { key, ...moment }, cancel);
  // An earlier try may have written it with the portion chosen before.
  return factor === null || isSame(factor, entry.portion) ? entry : resize(entry, factor);
}

/** Changes the portion of an entry. Resolves to its new state. */
export async function resize(entry, factor) {
  const { items } = portionOf(entry);
  const { id, revision, date, time, meal, title, flags } = entry;
  const fresh = await api.changeEntry(id, { revision, date, time, meal, title, flags, portion: factor, items: scaled(items, factor) });
  rememberPortion(fresh, { items });
  return fresh;
}
