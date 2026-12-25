// Products that the server finds by words in Open Food Facts. Asking costs
// others something, so it is only done when the person wants it, and what was
// found stays here for the way back.

import * as api from './api.js';
import { remembered } from './device.js';
import { isUnmeasured, itemOf } from './packages.js';
import { typedWords } from './words.js';

/** So many last answers are kept. */
const KEPT = 10;

/** Somebody may be just adding it: so long the server remembers it too. */
const NOTHING_MS = 600_000;

/** {answer, at} by what was looked for, the oldest first. */
const found = new Map();

/** With the accents: Open Food Facts finds something else for "cocka" than for "čočka". */
const keyOf = (text) => typedWords(text).join(' ');

/** Does the server look for products at all? */
export const isOn = () => remembered('session')?.product_search === true;
/** Is there a word to look for? Single letters are in every name. */
export const isSearchable = (text) => typedWords(text).some((word) => word.length > 1);
/** Would it be the same question? */
export const isSame = (one, other) => keyOf(one) === keyOf(other);
/** What was found for it before, null when nobody has asked. */
export function foundFor(text) {
  const { answer = null, at } = found.get(keyOf(text)) ?? {};
  return answer?.state === 'not_found' && Date.now() - at >= NOTHING_MS ? null : answer;
}

/** Asks for them: {state, message, products, credit} as the server says it. */
export async function find(text) {
  const answer = await api.findProducts(text.normalize('NFC'));
  if (answer.state === 'found' || answer.state === 'not_found') {
    found.delete(keyOf(text));
    found.set(keyOf(text), { answer, at: Date.now() });
    if (found.size > KEPT) found.delete(found.keys().next().value);
  }
  return answer;
}

/** Nobody else may see what was looked for. */
export const forget = () => found.clear();

/** Why the values of `name` are not there, for who is putting a meal together: there is no package to take a photo of. */
const unknownWords = (name, state) => (['busy', 'unavailable'].includes(state)
  ? `„${name}“ se teď nepodařilo načíst. Zkus to za chvíli, nebo dej „Nová položka“ a hodnoty zadej z\u00a0obalu.`
  : `U\u00a0„${name}“ Open Food Facts hodnoty nemá. Dej „Nová položka“ a zadej je z\u00a0obalu.`);

/**
 * One of the found products as a food for `itemsField`, so much of it as is
 * eaten usually. Its values are those that a scan would give, with its `doubts`;
 * the `unknown` ones have to be filled in, and so has the `weight` when nobody
 * can tell it.
 */
export async function itemOfProduct({ code, name }) {
  const { state, product, amount } = await api.product(code).catch((problem) => {
    if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
    return { state: 'unavailable' };
  });
  if (!product) throw new api.ApiError(unknownWords(name, state));
  const item = {
    ...itemOf({ ...product, code }, amount.value), flags: product.flags, doubts: product.doubts, ...(isUnmeasured(product, amount) && { weight: '' }),
  };
  // An own food goes by its number: the server counts it.
  if (product.food) return { ...item, food_id: product.food.id };
  const { missing } = product;
  return { ...item, ...Object.fromEntries(missing.map((name) => [name, null])), ...(missing.includes('fat') && { fat_high: null }), unknown: missing };
}
