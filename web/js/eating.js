// Writes food that is known already into the diary, without the model. All of
// it is safe to repeat.

import * as api from './api.js';
import { nutrientsOf } from './nutrients.js';
import { isSame, portionOf, rememberPortion, scaled } from './portion.js';
import { ownFoods } from './repertoire.js';
import { saveOver } from './saved.js';

/**
 * A dish of a question. `question` is {id, revision}, `dish` the chosen one as
 * it was shown, `factor` the part of its portion. Resolves to the entry. Its portion may be another
 * one: the dish was already written from another phone.
 */
export async function eat({ key, question, dish, factor, moment }, sending) {
  const { title, flags, position, items } = dish;
  const entry = await api.eatDish(question.id, position, { key, revision: question.revision, portion: factor, ...moment }, sending)
    .catch((problem) => {
      if (problem.status !== 404 && !(problem instanceof api.Conflict)) throw problem;
      // The question was deleted or analysed again meanwhile. What was chosen
      // from the older answer is still what was eaten. The key is the same, so
      // the server gives back what an earlier try has written.
      return api.addEntry({ key, title, flags, portion: factor, items: scaled(items, factor), ...moment }, sending);
    });
  rememberPortion(entry, dish);
  return entry;
}

/**
 * A product by its barcode; the server takes its own values, or `item` when it
 * does not know the code any more. What only this phone knew when it was
 * written, an `own` one, has the values that the person has seen.
 */
const eatProduct = ({ key, item, flags, moment }, sending) => {
  const { own, ...whole } = item;
  const { code, grams, source } = item;
  const write = (what) => api.addEntry({ key, ...moment, ...(flags && { flags }), items: [what] }, sending);
  if (own) return write(whole);
  return write({ code, grams, source }).catch((problem) => {
    if (problem.status !== 422) throw problem;
    return write(whole);
  });
};

/**
 * Something eaten before: `source` is {meal} of the own meals or {entry} of the
 * diary, by their numbers, or {item} of a scanned product, with what the person
 * said about its `flags`. `factor` is its portion, null as it was. `food`
 * {title, flags, items, unknown} is the whole portion when the part is known already:
 * then it is written at once, never as the whole first. A meal with its
 * `revision` is a part of a pot, as the person has seen it.
 */
export async function eatAgain({ key, source, factor, food = null, flags, moment }, sending) {
  if (food && factor !== null) {
    const { title, flags, items, unknown = [] } = food;
    const write = () => api.addEntry({ key, title, flags, portion: factor, items: scaled(items, factor), unknown, ...moment }, sending);
    // The recipe was changed or deleted meanwhile. What was eaten is still what
    // the person saw. With the same key an earlier try is not written again.
    const isOther = (problem) => problem.status === 404 || (problem instanceof api.Conflict && problem.code === null);
    const part = await (source.revision === undefined ? write()
      : api.eatMeal(source.meal, { key, ...moment, revision: source.revision, portion: factor }, sending).catch((problem) => {
        if (!isOther(problem)) throw problem;
        return write();
      }));
    rememberPortion(part, food);
    return part;
  }
  const entry = source.item ? await eatProduct({ key, item: source.item, flags, moment }, sending) : source.meal
    ? await api.eatMeal(source.meal, { key, ...moment, portion: factor ?? 1 }, sending)
    : await api.copyEntry(source.entry, { key, ...moment }, sending);
  // An earlier try may have written it with the portion chosen before.
  return factor === null || isSame(factor, entry.portion) ? entry : resize(entry, factor, sending);
}

/** The server keeps the added fat behind the others. */
const fatLast = (items) => [...items.filter(({ added }) => !added), ...items.filter(({ added }) => added)];

/** Is it only more or less of one that was there `before`, with nothing else changed? */
const isAmount = (item, before) => before.some((old) => {
  if (!old.source || old.name !== item.name || old.code !== item.code || old.grams === item.grams) return false;
  const times = item.grams / old.grams;
  const now = nutrientsOf(item);
  return Object.entries(nutrientsOf(old)).every(([name, value]) => (value === null || now[name] === null ? now[name] === value : Math.abs(now[name] - value * times) < 1e-6 * (1 + now[name])));
});

/**
 * How a meal that is sent looks when it is stored, for `holds`: only what is
 * sure. What is not said follows from the rest, the flags from the items and
 * the kind of meal from the time. The values of an own food are counted there,
 * so are those of another amount of a product that was there `before`, and
 * whether an item still is what its package says is decided there.
 */
export const asStored = ({ items, ...content }, before = []) => ({
  ...Object.fromEntries(Object.entries(content).filter(([, value]) => value !== null && value !== undefined)),
  items: fatLast(items).map(({ source, code, flags, ...item }) => {
    if (item.food_id) return { name: ownFoods().find(({ id }) => id === item.food_id)?.name ?? '', grams: item.grams };
    return isAmount({ ...item, code }, before) ? { name: item.name, grams: item.grams } : item;
  }),
});

/**
 * Saves `content`, which is all of it, over an entry as it was shown. Throws
 * `Changed` when somebody else changed it meanwhile. Resolves to its new state.
 */
export const rewrite = ({ id, revision, items }, content, sending) => saveOver({
  revision,
  sent: asStored(content, items),
  save: () => api.changeEntry(id, { revision, ...content }, sending),
  load: () => api.entry(id, sending),
});

/** Changes the portion of an entry. Resolves to its new state. */
export async function resize(entry, factor, sending) {
  const { items } = portionOf(entry);
  const { id, revision, date, time, meal, title, flags } = entry;
  // Of a part whose whole this phone does not know, the whole is only counted from
  // it: then the amount is another one of what the entry has.
  const fresh = await rewrite({ id, revision, items: [...items, ...entry.items] }, { date, time, meal, title, flags, portion: factor, items: scaled(items, factor) }, sending);
  rememberPortion(fresh, { items });
  return fresh;
}
