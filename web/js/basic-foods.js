// Ordinary foods that everybody can look up, with values from USDA FoodData
// Central. They come with the pages, so they are here without a signal too.

import { LIST } from './basic-foods-list.js';
import { grams, inHundred, kcal } from './format.js';
import { COUNTED, DETAILS } from './nutrients.js';
import { ofPortion } from './portion.js';
import { plain, stem, typedWords, wordsOf } from './words.js';

/** What nobody has to be asked about: the list says that there is nothing of it. */
const NONE = '-';
const FLAGS = { f: 'fried', m: 'fatty_meat', c: 'cream', a: 'alcohol', s: 'spicy', b: 'bloating' };
/** What a list of hits may have at most: nobody reads more. */
const MOST = 20;
/** The server rounds, so the same values may differ this much. */
const SAME = { kcal: 1.1, protein: 0.11, carbs: 0.11, fat: 0.11, fat_high: 0.11, fiber: 0.11, saturated_fat: 0.11, sugars: 0.11, salt: 0.011 };

const written = (text) => text.trim().toLocaleLowerCase('cs').normalize('NFC');

/** Flags from their letters, null when the list does not know them. */
const flagsOf = (letters) => (letters === '' ? null : letters === NONE ? [] : [...letters].map((letter) => FLAGS[letter]));

/** A line as tools/basic-foods/build.py writes it. */
function read(line) {
  const [name, others, usual, ...rest] = line.split('|');
  const [energy, protein, carbs, fat, high, fiber] = rest.slice(0, 6).map(Number);
  const [saturated, sugars, salt] = rest.slice(6, 9).map((text) => (text === '' ? null : Number(text)));
  const [flags, estimated] = rest.slice(9);
  return {
    name, usual: Number(usual), flags: flagsOf(flags), isEstimate: estimated === 'o',
    values: { kcal: energy, protein, carbs, fat, fat_high: rest[4] === '' ? fat : high, fiber, saturated_fat: saturated, sugars, salt },
    names: [name, ...others.split(', ').filter(Boolean)].map((text) => {
      const words = wordsOf(text);
      return { written: written(text), text: plain(text), words, stems: words.map(stem) };
    }),
  };
}

let foods = null;
/** Taken apart when somebody first needs it, in its order: the more usual ones come first. */
const all = () => { foods ??= LIST.split('\n').map(read); return foods; };

/** How far one of the names is from what was typed, Infinity when it is something else. */
function distance({ written: exact, text, words, stems }, wanted) {
  if (exact === wanted.written) return 0;
  // Only the accents are other ones: horká and hořká.
  if (text === wanted.text) return 0.5;
  const begun = wanted.stems.map((part) => words.findIndex((word, position) => word.startsWith(part) || stems[position].startsWith(part)));
  if (begun.includes(-1)) return Infinity;
  const isWhole = wanted.stems.every((part) => stems.includes(part));
  // Without an ending different words look the same, zelí and želé: only among hits that are equal otherwise it matters.
  const changed = wanted.words.every((part) => words.some((word) => word.startsWith(part))) ? 0 : 0.5;
  if (isWhole && stems.length === wanted.stems.length) return 1 + changed;
  const isFirst = begun.includes(0);
  if (isWhole) return (isFirst ? 2 : 3) + changed;
  return (isFirst ? 4 : 5) + changed;
}

/** Foods for the typed text, the one that is most likely meant first. */
function found(text) {
  const wanted = { written: written(text), text: plain(text).trim(), words: wordsOf(text), stems: wordsOf(text).map(stem) };
  if (wanted.stems.length === 0) return [];
  return all().map((food) => ({ food, far: Math.min(...food.names.map((name) => distance(name, wanted))) }))
    .filter(({ far }) => far < Infinity).sort((a, b) => a.far - b.far).map(({ food }) => food);
}

/** What stands by a basic food where it is offered. */
const about = ({ values, isEstimate }) => `základní potravina${isEstimate ? ', odhad' : ''}, ${grams(values.fat_high)} tuku a\u00a0${kcal(values.kcal)} ${inHundred('g')}`;

/** Basic foods for the typed text, as `itemsField` takes them, a usual portion of each. */
export const basicOffers = (text) => found(text).slice(0, MOST).map((food) => ({
  from: 'basic', name: food.name, grams: food.usual, ...ofPortion(food.values, food.usual / 100), flags: food.flags, about: about(food),
}));

/** Words of the names by how they look without accents, the more usual food first. */
let accents = null;
/** `text` with the accents that its words have in the list, null when nothing would change: cocka is čočka there. */
export function withAccents(text) {
  if (!accents) {
    accents = new Map();
    for (const word of all().flatMap(({ names }) => names).flatMap((name) => typedWords(name.written))) {
      if (!accents.has(plain(word))) accents.set(plain(word), word);
    }
  }
  const words = typedWords(text);
  const better = words.map((word) => (word === plain(word) ? accents.get(word) ?? word : word));
  return String(better) === String(words) ? null : better.join(' ');
}

/**
 * The basic food that an item is, null when it is another one. The diary keeps
 * only the values, so they are compared: one that was changed is the person's.
 */
export function basicFood({ name, grams: size, source, unit, ...values }) {
  if (source || unit === 'ml' || !(size > 0)) return null;
  const food = all().find((one) => one.name === name);
  // What was written before the diary had them, says nothing about the details.
  const isUnsaid = (key) => DETAILS.includes(key) && (values[key] == null || food.values[key] === null);
  const isSame = food && Object.entries(ofPortion(food.values, size / 100)).every(([key, value]) => isUnsaid(key) || Math.abs(values[key] - value) <= SAME[key]);
  return isSame ? food : null;
}

/** Where the values of an item come from when they are those of a basic food, else null. */
export function basicSource(item) {
  const food = basicFood(item);
  // Anybody writes that water has nothing.
  if (!food || COUNTED.every((name) => food.values[name] === 0)) return null;
  return food.isEstimate ? 'základní potravina, odhad z\u00a0receptu podle USDA' : 'základní potravina, USDA';
}
