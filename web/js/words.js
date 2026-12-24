// Looking for food by what people type: without accents, with any ending.

export const plain = (text) => text.toLocaleLowerCase('cs').normalize('NFD').replace(/\p{M}/gu, '');
export const wordsOf = (text) => plain(text).split(/[^\p{L}\p{N}]+/u).filter(Boolean);

const ENDINGS = /(?:ami|emi|eho|emu|ach|ech|ich|ych|em|im|um|ym)$/;
/** Shorter ones begin too many words. */
const MIN_STEM = 3;

/** The e that comes and goes: párek and párky, okurka and okurek. */
const PASSING_E = /(?<=..[^aeiouy])e(?=[kc]$)/;

/** A plain word without its ending: jablko, jablkem and jablek are the same. */
export function stem(word) {
  const cut = word.replace(ENDINGS, '');
  if (cut !== word && cut.length > MIN_STEM) return cut;
  let end = word.length;
  while (end > MIN_STEM && 'aeiouy'.includes(word[end - 1])) end -= 1;
  return word.slice(0, end).replace(PASSING_E, '');
}

/** Does the plain `word` begin with this stem, whatever its own ending? */
export const begins = (word, part) => word.startsWith(part) || stem(word).startsWith(part);

/** Does each word of `text` begin some word of `name`? Accents and endings do not matter. */
export function matches(name, text) {
  const words = wordsOf(name);
  return wordsOf(text).map(stem).every((part) => words.some((word) => begins(word, part)));
}
