// Looking for food by what people type: without accents, with any ending.

export const plain = (text) => text.toLocaleLowerCase('cs').normalize('NFD').replace(/\p{M}/gu, '');
const split = (text) => text.split(/[^\p{L}\p{N}]+/u).filter(Boolean);
export const wordsOf = (text) => split(plain(text));
/** The same words with the accents that were typed, in small letters: for who tells them apart. */
export const typedWords = (text) => split(text.normalize('NFC').toLocaleLowerCase('cs'));

/** What is before an ending has at least three letters: shorter ones begin too many words. */
const ENDINGS = /^(.{4,})(?:ami|emi|ach|ech|ich|ych)$|^(.{3,})(?:eho|emu|iho|imu|em|im|um|ym)$/;
const MIN_STEM = 3;

/** The e that comes and goes: párek and párky, okurka and okurek, mrkev and mrkve. */
const PASSING_E = /^(.{2,}[^aeiouy])e([kcv])$/;

/** A plain word without its ending: jablko, jablkem and jablek are the same. */
export function stem(word) {
  const [, long, short] = ENDINGS.exec(word) ?? [];
  const cut = long ?? short ?? word;
  let end = cut.length;
  while (end > MIN_STEM && 'aeiouy'.includes(cut[end - 1])) end -= 1;
  return cut.slice(0, end).replace(PASSING_E, '$1$2');
}

/** Does the plain `word` begin with this stem, whatever its own ending? */
export const begins = (word, part) => word.startsWith(part) || stem(word).startsWith(part);

/** Does each word of `text` begin some word of `name`? Accents and endings do not matter. */
export function matches(name, text) {
  const words = wordsOf(name);
  return wordsOf(text).map(stem).every((part) => words.some((word) => begins(word, part)));
}
