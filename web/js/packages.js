// What this phone knows about a product by itself: the values from its package
// that wait for the server, and own foods. With them it can be written down
// without a signal.

import { remember, remembered } from './device.js';
import { flagsRead } from './flags.js';
import { nutrientsOf, possible } from './nutrients.js';
import { queue, revise, send, unsent } from './queue.js';
import { lastAmount, learnFood, ownFoods } from './repertoire.js';
import { forgetTable, tableState } from './tables.js';

/** For so long a form waits whether the server takes it, then it goes on without that. */
const PATIENCE_MS = 3000;
/** Of which nobody knows how much it was: as the server offers it. */
const USUAL = 100;

/** The values of this product that the server does not have yet, or refused: a job of the queue, null when there are none. */
export const foodOnWay = (barcode) => unsent('food').find((job) => job.barcode === barcode) ?? null;

/** What was read from the photo of its table, null when nothing (yet). */
const readFrom = (barcode) => tableState(barcode)?.values ?? null;

/** Does this phone know better than the server what is on the package? */
export const isRewritten = (barcode) => foodOnWay(barcode) !== null || readFrom(barcode) !== null;

/**
 * {name, per_100, unit, flags, flags_from} with the `food` that is stored; null
 * when this phone knows nothing. What was read from a photo is `unchecked`, with its
 * `missing` and `doubts`; `about` is what else is known about the product.
 */
function known(barcode, about) {
  const waiting = foodOnWay(barcode);
  if (waiting) return { ...waiting.content, food: waiting.stored };
  const read = readFrom(barcode);
  if (read) return { ...read, name: read.name ?? about?.name ?? null, ...flagsRead(read, about), food: about?.food ?? null, unchecked: true };
  const food = ownFoods().find(({ codes }) => codes?.includes(barcode));
  return food ? { ...food, food } : null;
}

/** So many names of products that were looked up here are kept. */
const NAMES = 100;
/** By what the person can tell it from others, null when this phone has not seen it yet. */
export const nameOf = (barcode) => known(barcode)?.name ?? remembered('products')?.find(([code]) => code === barcode)?.[1] ?? null;

/** The values are of the food as it is eaten, not of what is in the package. */
export const isPrepared = ({ doubts }) => doubts.some(({ code }) => code === 'prepared');
/** Prepared food of an unknown portion: any number would be made up. */
export const isUnmeasured = (product, { from }) => from === 'usual' && isPrepared(product);

/** So much of a product with its values, from those in 100: the ones of another amount are rounded already. */
export function itemOf({ name, unit, source, code, per_100: values }, amount) {
  const share = (value) => ((value ?? 0) * amount) / 100;
  const { kcal, protein, carbs, fat, fat_high: high, fiber } = values;
  const known = (value) => (value === null ? null : share(value));
  const { saturated_fat: saturated, sugars, salt } = nutrientsOf(possible(values, 100));
  return {
    name, grams: amount, unit, source, code,
    kcal: share(kcal), protein: share(protein), carbs: share(carbs), fat: share(fat), fat_high: share(high ?? fat), fiber: share(fiber),
    saturated_fat: known(saturated), sugars: known(sugars), salt: known(salt),
  };
}

/**
 * The answer about a product as the server gives it, made of what the phone
 * knows; null when it knows nothing. It is `own`: only the server can judge it,
 * so there is no verdict in it and nothing about the day. `about` as in `known`.
 */
export function ownAnswer(barcode, about = null) {
  const product = known(barcode, about);
  if (!product) return null;
  // Printed on the package, so other values change nothing about it.
  const { serving = null, package: whole = null } = about?.unit === product.unit ? about : {};
  const { name, per_100, unit, flags, food, missing = [], doubts = [], unchecked = false, flags_from: from = flags ? 'own_food' : null } = product;
  const last = lastAmount(barcode, unit);
  const amount = { value: last ?? USUAL, unit, from: last === null ? 'usual' : 'last' };
  return {
    code: barcode, state: 'found', message: null, own: true, unchecked,
    product: {
      source: 'own_food', food, name, brand: null, quantity: null, unit, per_100, missing, serving, package: whole,
      flags, flags_from: from, doubts, credit: null,
    },
    amount, item: ownItem(product, barcode, amount.value), verdict: null, after: null, most: null, diet: null, energy: null, asked: {},
  };
}
/** `own` says that the server is to take these values, whatever it knows. */
const ownItem = (product, code, amount) => ({ ...itemOf({ ...product, source: 'own_food', code }, amount), own: true });

/** Resolves when the server has the job or refused it, or when that takes long: to the job, null when it is done. */
const settled = (key) => new Promise((resolve) => {
  const ending = new AbortController();
  const end = (job) => {
    ending.abort();
    clearTimeout(limit);
    resolve(job);
  };
  const find = () => unsent('food').find((job) => job.key === key) ?? null;
  const look = () => {
    const job = find();
    if (!job || job.state === 'refused' || job.problem) end(job);
  };
  const limit = setTimeout(() => end(find()), PATIENCE_MS);
  queue.addEventListener('change', look, { signal: ending.signal });
  look();
});

/**
 * Hands over what was read from a package: `content` as in `keepFood`, over the
 * food `stored`. What waits for the same product is put right. Resolves to
 * {job, safe}: `job` is null when the server has it already.
 */
export async function savePackage(barcode, { stored, content }) {
  const before = foodOnWay(barcode);
  const job = { title: content.name, stored, content, typed: null };
  const { key, safe } = before
    ? { key: before.key, safe: await revise(before.key, { ...job, former: before.tried ? [...before.former, before.content] : before.former }) }
    : await send({ kind: 'food', barcode, former: [], ...job });
  await forgetTable(barcode);
  for (const meal of unsent('again').filter(({ source }) => source?.item?.own && source.item.code === barcode)) {
    const item = ownItem(content, barcode, meal.source.item.grams);
    await revise(meal.key, { source: { item }, title: content.name, totals: nutrientsOf(item), ...(content.flags && { flags: content.flags }) });
  }
  return { job: await settled(key), safe };
}

queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.kind === 'food') learnFood(result);
  if (job.kind === 'scan' && result.product?.name) remember('products', [[job.barcode, result.product.name], ...(remembered('products') ?? []).filter(([code]) => code !== job.barcode)].slice(0, NAMES));
});
