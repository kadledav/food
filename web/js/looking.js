// What a barcode stands for, together with the question: an answer holds only
// for the amount, the flags and the moment that it was asked for.

import { product } from './api.js';

const sameFlags = (one, other) => [...one ?? ['?']].sort().join() === [...other ?? ['?']].sort().join();
const sameMoment = (one, other) => ['date', 'time', 'meal'].every((part) => (one[part] ?? '') === (other[part] ?? ''));

/**
 * The answer of the server with `asked` {moment, amount, flags, at}: `amount`
 * and `flags` are undefined when the server was to suggest them.
 */
export async function lookUp({ barcode, moment, amount, flags }, sending) {
  const at = Date.now();
  const answer = await product(barcode, { ...moment, amount, flags }, sending);
  return { ...answer, asked: { moment, amount, flags, at } };
}

/** Is `answer` about this moment? Then what is left of the day and of the meal holds. */
export const isOfMoment = ({ asked }, moment) => sameMoment(asked.moment, moment);

/** Is it the answer to exactly this? Then its verdict holds too. */
export const isAbout = (answer, { moment, amount, flags }) => isOfMoment(answer, moment)
  && (answer.asked.amount ?? answer.amount.value) === amount && sameFlags(answer.asked.flags, flags);
