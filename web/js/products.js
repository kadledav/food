// Products that the server finds by words in Open Food Facts. Asking costs
// others something, so it is only done when the person wants it, and what was
// found stays here for the way back.

import * as api from './api.js';
import { remembered } from './device.js';
import { itemOf } from './packages.js';
import { wordsOf } from './words.js';

/** So many last answers are kept. */
const KEPT = 10;

/** Answers by what was looked for, the oldest first. */
const found = new Map();

const keyOf = (text) => wordsOf(text).join(' ');

/** Does the server look for products at all? */
export const isOn = () => remembered('session')?.product_search === true;
/** Is there a word to look for? Single letters are in every name. */
export const isSearchable = (text) => wordsOf(text).some((word) => word.length > 1);
/** Would it be the same question? */
export const isSame = (one, other) => keyOf(one) === keyOf(other);
/** What was found for it before, null when nobody has asked. */
export const foundFor = (text) => found.get(keyOf(text)) ?? null;

/** Asks for them: {state, message, products, credit} as the server says it. */
export async function find(text) {
  const answer = await api.findProducts(text);
  if (answer.state === 'found' || answer.state === 'not_found') {
    found.delete(keyOf(text));
    found.set(keyOf(text), answer);
    if (found.size > KEPT) found.delete(found.keys().next().value);
  }
  return answer;
}

/** Nobody else may see what was looked for. */
export const forget = () => found.clear();

/**
 * The product with this code as a food for `itemsField`, so much of it as is
 * eaten usually. Its values are those that a scan would give; the `unknown`
 * ones have to be filled in.
 */
export async function itemOfProduct(code) {
  const { product, amount, message } = await api.product(code);
  if (!product) throw new api.ApiError(message);
  const item = { ...itemOf({ ...product, code }, amount.value), flags: product.flags };
  // An own food goes by its number: the server counts it.
  if (product.food) return { ...item, food_id: product.food.id };
  const { missing } = product;
  return { ...item, ...Object.fromEntries(missing.map((name) => [name, null])), ...(missing.includes('fat') && { fat_high: null }), unknown: missing };
}
