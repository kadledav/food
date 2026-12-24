// Ordinary foods that everybody can look up, with values from USDA FoodData
// Central. They come with the pages, so they are here without a signal too.

import { LIST } from './basic-foods-list.js';
import { grams, inHundred, kcal } from './format.js';
import { ofPortion } from './portion.js';
import { begins, plain, stem, wordsOf } from './words.js';

const FLAGS = { f: 'fried', m: 'fatty_meat', c: 'cream', a: 'alcohol', s: 'spicy', b: 'bloating' };
/** What a list of hits may have at most: nobody reads more. */
const MOST = 20;
/** The server rounds, so the same values may differ this much. */
const SAME = { kcal: 1.1, protein: 0.11, carbs: 0.11, fat: 0.11, fat_high: 0.11, fiber: 0.11 };

/** A line as tools/basic-foods/build.py writes it. */
function read(line) {
  const [name, others, usual, ...rest] = line.split('|');
  const [energy, protein, carbs, fat, high, fiber] = rest.slice(0, 6).map(Number);
  const [flags, estimated] = rest.slice(6);
  return {
    name, usual: Number(usual), flags: [...flags].map((letter) => FLAGS[letter]), isEstimate: estimated === 'o',
    values: { kcal: energy, protein, carbs, fat, fat_high: rest[4] === '' ? fat : high, fiber },
    names: [name, ...others.split(', ').filter(Boolean)].map((text) => {
      const words = wordsOf(text);
      return { text: plain(text), words, stems: words.map(stem) };
    }),
  };
}

let foods = null;
/** Taken apart when somebody first needs it, in its order: the more usual ones come first. */
const all = () => { foods ??= LIST.split('\n').map(read); return foods; };

/** How far one of the names is from what was typed, Infinity when it is something else. */
function distance({ text, words, stems }, wanted) {
  if (text === wanted.text) return 0;
  const begun = wanted.stems.map((part) => words.findIndex((word) => begins(word, part)));
  if (begun.includes(-1)) return Infinity;
  const isWhole = wanted.stems.every((part) => stems.includes(part));
  // Without an ending different words look the same: zelí and želé.
  const literal = wanted.words.every((part) => words.some((word) => word.startsWith(part))) ? 0 : 2;
  if (isWhole && stems.length === wanted.stems.length) return 1 + literal;
  const isFirst = begun.includes(0);
  if (isWhole) return (isFirst ? 2 : 3) + literal;
  return (isFirst ? 4 : 5) + literal;
}

/** Foods for the typed text, the one that is most likely meant first. */
function found(text) {
  const wanted = { text: plain(text).trim(), words: wordsOf(text), stems: wordsOf(text).map(stem) };
  if (wanted.stems.length === 0) return [];
  return all().map((food) => ({ food, far: Math.min(...food.names.map((name) => distance(name, wanted))) }))
    .filter(({ far }) => far < Infinity).sort((a, b) => a.far - b.far).map(({ food }) => food);
}

/** What stands by a basic food where it is offered. */
const about = ({ values, isEstimate }) => `základní potravina${isEstimate ? ', odhad' : ''}, ${grams(values.fat_high)} tuku a\u00a0${kcal(values.kcal)} ${inHundred('g')}`;

/** Basic foods for the typed text, as `itemsField` takes them, a usual portion of each. */
export const basicOffers = (text) => found(text).slice(0, MOST).map((food) => ({
  name: food.name, grams: food.usual, ...ofPortion(food.values, food.usual / 100), flags: food.flags, about: about(food),
}));

/**
 * Where the values of an item come from when they are those of a basic food,
 * null when they are not. The diary keeps only the values, so they are compared: one that was changed is the person's.
 */
export function basicSource({ name, grams: size, source, unit, ...values }) {
  if (source || unit === 'ml' || !(size > 0)) return null;
  const food = all().find((one) => one.name === name);
  if (!food) return null;
  const same = Object.entries(ofPortion(food.values, size / 100)).every(([key, value]) => Math.abs(values[key] - value) <= SAME[key]);
  if (!same) return null;
  return food.isEstimate ? 'základní potravina, odhad z\u00a0receptu podle USDA' : 'základní potravina, USDA';
}
