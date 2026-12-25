// What the server did not take as it is: another try would end the same, so the
// person puts it right. Until then the job stays as it was, with its reason.

import * as api from './api.js';
import * as diary from './diary.js';
import { detailsOf } from './nutrients.js';
import { portionOf, scaled } from './portion.js';
import { keepDraft, MEAL_JOBS, revise, unsent } from './queue.js';
import { ownMeal } from './repertoire.js';

const refusedOf = (key, kinds) => unsent(...kinds).find((job) => job.key === key && job.state === 'refused') ?? null;

/** One that was described for the model is a draft again, with its photo, for the form it came from. */
export async function backToForm(key) {
  const job = refusedOf(key, ['meal', 'question']);
  if (job) await keepDraft({ moment: job.moment ?? {}, problem: null, code: null, tried: false, wasRefused: job.kind === 'meal' }, job);
}

/** A sum as one item: {values, unknown}, `unknown` are the names of those that it does not say and has to. */
function summed({ kcal, protein, carbs, fat_high: high, fat = high, fiber, ...others }) {
  const values = { kcal, protein, carbs, fat, fat_high: high, fiber };
  return { ...values, ...detailsOf(others), unknown: Object.keys(values).filter((name) => values[name] == null) };
}

/** The address of the screen where a meal without a form of its own is put right. */
export const mendAddress = ({ key, source }) => (source?.item ? `#/kod/${key}` : `#/oprava/${key}`);

/** What the entry consists of that it was to be a copy of, null when nobody knows any more. */
async function copied(id, factor) {
  const entry = diary.knownEntry(id) ?? await api.entry(id).catch((problem) => {
    if (problem instanceof api.ApiError && (problem.passing || problem.status === 404)) return null;
    throw problem;
  });
  return entry && { flags: entry.flags, unknown: entry.unknown, items: factor === null ? entry.items : scaled(portionOf(entry).items, factor) };
}

/**
 * The meal of a refused job for the editor: {title, flags, items, unknown, moment,
 * guessed}, null when there is no such job. `guessed`: only the sum is known,
 * so it is one item without grams, which nobody knows. `unknown` of
 * that item are the names of the values that nobody knows even of the sum.
 */
export async function mealToMend(key) {
  const job = refusedOf(key, MEAL_JOBS);
  if (!job) return null;
  const { title: name, dish, source, factor = null, totals, moment } = job;
  const title = dish?.title ?? name ?? '';
  const food = dish ?? job.food;
  if (food) return { title, moment, guessed: false, flags: food.flags, unknown: food.unknown ?? [], items: scaled(food.items, factor ?? 1) };
  const own = source?.meal ? ownMeal(source.meal) : null;
  const known = own ? { flags: own.flags, unknown: own.unknown, items: scaled(own.items, (factor ?? 1) / own.portions) } : source?.entry ? await copied(source.entry, factor) : null;
  if (known) return { title, moment, guessed: false, ...known };
  const part = factor ?? 1;
  const items = totals ? scaled([{ name: title, ...summed(totals) }], part).map((item) => ({ ...item, grams: null })) : [];
  return { title, moment, guessed: items.length > 0, flags: null, unknown: [], items };
}

/** Sends it again as `food` {title, flags, items, unknown} eaten at `moment`; `totals` as in `reckoning`. Resolves to false when the phone could not store it. */
export const sendMended = (key, { food, moment, totals }) => revise(key, {
  kind: 'again', dish: null, question: null, source: {}, title: food.title, totals, food, unknown: food.unknown?.length > 0, factor: 1, flags: food.flags, moment, others: diary.knownEntries(moment.date), tried: false,
});
