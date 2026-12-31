// Pieces that more screens show: the butter, a state, a picture, the contents.

import { ApiError, photoAddress } from './api.js';
import { isPartlyKnown } from './as-left.js';
import { basicSource } from './basic-foods.js';
import { cancel, h, icon, sheet } from './dom.js';
import { amount as amountInput, field, form, numberOf } from './form.js';
import { brief, fullDay, grams, gramsLeft, inHundred, kcal, measure, number, plural, range, tied } from './format.js';
import { nutritionTable } from './nutrition-table.js';
import { MOST_PORTIONS, ofPortion, portionChoices } from './portion.js';

/** A round step that cuts the limit into three to six parts. */
const step = (limit) => [1, 2, 5, 10, 20, 25, 50, 100].find((size) => limit / size <= 6) ?? 100;

/**
 * The day's fat as a stick of butter with a scale in grams, like the one on
 * its wrapper: what is left of it is what may still be eaten. `slice` marks
 * the piece that one meal took. Over the limit it is always full of red.
 * Decorative, the same is always said in words.
 */
export function butter({ limits, eaten, left }, slice = 0) {
  const over = eaten > limits.day;
  const share = (value) => `${Math.min(100, (value / limits.day) * 100)}%`;
  const size = step(limits.day);
  const marks = Array.from({ length: Math.floor(limits.day / size) + 1 }, (_, index) => index * size)
    // The last one belongs to the end of the stick.
    .filter((mark) => mark === 0 || limits.day - mark >= size / 2);
  const place = (element, start) => {
    element.style.left = share(start);
    return element;
  };
  const block = h('div', { class: 'butter-left', hidden: left <= 0 });
  block.style.width = share(left);
  const cut = !over && slice > 0 && left < limits.day && place(h('div', { class: 'butter-slice' }), left);
  if (cut) cut.style.width = share(Math.min(slice, limits.day - left));
  return h('div', { class: `butter ${over ? 'over' : ''}`, 'aria-hidden': 'true' },
    h('div', { class: 'butter-stick' },
      cut,
      block,
      marks.slice(1).map((mark) => place(h('i', { class: mark < left ? 'on' : '' }), mark))),
    h('div', { class: 'butter-scale' },
      [...marks, limits.day].map((mark) => place(h('span', {}, number(mark)), mark))));
}

/** The state of an entry without a verdict, in the same shape. */
/** How much of a food it is and what is in it: "100 g, 90 kcal, 5 g tuku". */
export const amountWords = (item) => `${measure(item)}, ${kcal(item.kcal)}, ${mostFat(item)} tuku`;

export const status = (name, text) => h('p', { class: `verdict ${name}` }, icon(name), h('span', {}, text));

/** Why the values of a product may be wrong, as the server says it, and what can be done; null when nothing is. */
export const doubtsNote = (doubts, wayOut = null) => (doubts.length > 0 ? h('div', { class: 'doubts' }, doubts.map(({ message }) => h('p', {}, tied(message))), wayOut) : null);

/** A small picture of an entry, or a mark that it was written. */
export function thumbnail(entry) {
  const photo = entry.analysis?.photo;
  if (!photo) return h('span', { class: 'thumbnail' }, icon('write'));
  return h('img', { class: 'thumbnail', src: photoAddress(photo, 'small'), alt: '', width: 72, height: 72 });
}

/** What to call an entry before the model names it. */
export const title = ({ title: name, analysis }) => tied(name || brief(analysis?.note ?? '') || (analysis?.photo ? 'Jídlo z fotky' : 'Jídlo'));

/** So long after a meal nobody waits for its analysis any more. */
const FRESH_MS = 3_600_000;
/** How long a reason that passes by itself holds: the day is out at midnight, Claude answers again sooner. The limit of a month can be raised any time. */
const HOLDS = { busy: FRESH_MS, unavailable: FRESH_MS, daily_limit: 24 * FRESH_MS, spending_limit: 24 * FRESH_MS };
/** Then it does not matter any more why something failed before, nor can it be tried again. */
export const SWITCHED_OFF = 'Rozbory má tvůj účet vypnuté, zapnout je může správce.';
/**
 * Why there are no values, empty when that is long over. `isNew` when it was
 * tried just now, `isOff` when the account may ask nothing now.
 */
export function failureWords({ date, time, items = [], analysis: { failure } }, { isNew = false, isOff = false } = {}) {
  if (isOff) return `${SWITCHED_OFF}${items.length > 0 ? '' : ' Hodnoty doplň ručně.'}`;
  if (isNew) return failure.message;
  // It may ask again.
  if (failure.code === 'not_allowed') return '';
  return Date.now() - new Date(`${date}T${time}`).getTime() <= (HOLDS[failure.code] ?? Infinity) ? failure.message : '';
}
/** Why a question has no answer. */
export const unansweredWords = ({ analysis: { failure } }, isOff) => (isOff ? `${SWITCHED_OFF} Jídlo můžeš zapsat ručně.` : failure?.message ?? '');

/** What to call a question: its dish, how many there are to choose from, or what was asked. */
export function questionTitle({ analysis, dishes }) {
  if (dishes.length > 1) return `${plural(dishes.length, 'jídlo', 'jídla', 'jídel')} na výběr`;
  return tied(dishes[0]?.title || brief(analysis.note ?? '') || 'Dotaz z fotky');
}

/**
 * What is left of the day, or how much over it is, also as shown. `missing`
 * meals have no values, so the number is only a bound: `bound` is the word
 * for it with a space, or empty.
 */
export function balance({ limits, eaten, left, missing }) {
  const over = eaten > limits.day;
  const amount = over ? eaten - limits.day : left;
  // "do 1 g" is the most it can be: right for what is left, wrong for what more may come to.
  const isLeast = over && missing > 0;
  const text = isLeast && amount < 1 ? `${number(Math.max(amount, 0.1))}\u00a0g` : over ? grams(amount) : gramsLeft(amount);
  const bound = isLeast ? 'nejméně ' : missing > 0 && amount >= 1 ? 'nejvýš ' : '';
  return { over, amount, text, bound };
}

/** The likely and the upper estimate of fat; `limits` are null without the diet. */
export const fatRange = ({ fat, fat_high: high }, limits) => range(fat, high, limits?.meal);

/** The same when a value may be a mistake: what is written on the package, then what it could be. */
export const doubtedFat = (food, limits) => (food.fat_high > food.fat ? `${grams(food.fat)}, možná až ${grams(food.fat_high, limits?.meal)}` : fatRange(food, limits));

/** One number for a list: "až 21 g", or "8 g" when it is known exactly. */
export const mostFat = ({ fat, fat_high: high }, limit) => {
  const text = grams(high, limit);
  return high > fat && /^\d/.test(text) ? `až\u00a0${text}` : text;
};

/** The same of food with something in it that is in no sum: when it is `incomplete`, no number is the most. */
export const eatenFat = (totals, incomplete, limit) => (incomplete ? `nejméně ${range(totals.fat, totals.fat_high, limit)}` : mostFat(totals, limit));

/** Whose the values are, as their licence wants it; `fetched` is the day when they came, if it is known. */
export const creditLine = ({ name, url, licence, licence_url: terms, fetched = null }) => h('p', { class: 'hint credit' }, 'Hodnoty z ',
  h('a', { href: url, target: '_blank', rel: 'noopener' }, name), ', licence ',
  h('a', { href: terms, target: '_blank', rel: 'noopener' }, licence), fetched && `, staženo ${fullDay(fetched)}`, '.');

/** What a meal does to the day: a sentence, or its parts, over the butter. */
export const impact = (diet, fat, ...said) => h('div', { class: 'impact' }, h('p', {}, said), butter(diet, fat));

function byWeight(weighs, take) {
  const own = amountInput('portion-grams', NaN, { unit: 'g' });
  return form({ button: 'Použít', quiet: true, onsubmit: () => {
    const portion = numberOf(own) / weighs;
    if (!(portion > 0 && portion <= MOST_PORTIONS)) throw new ApiError(`Napiš 1 až ${number(MOST_PORTIONS * weighs)}\u00a0g.`, 422);
    take(portion);
  } }, field('Nebo podle váhy (g)', own));
}

/**
 * Asks how much; resolves to the part of the portion, or null. `about` are
 * sentences over the choice, `fits` the part that would fit, offered too,
 * `weighs` how many grams a portion has, when it can be told by weight too.
 */
export async function askPortion(question, { about = [], fits = null, weighs = null } = {}) {
  let chosen = null;
  await sheet(question, (close) => [
    ...about.filter(Boolean).map((text) => h('p', {}, text)),
    h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' },
      portionChoices(fits).map(({ size, label, name }) => h('button', { type: 'button', 'aria-label': name, onclick: () => { chosen = size; close(); } }, label))),
    weighs !== null && byWeight(weighs, (portion) => { chosen = portion; close(); }),
    cancel(close),
  ]);
  return chosen;
}

/** Where the values of an item come from, when they are no estimate. */
const SOURCES = { open_food_facts: 'Open\u00a0Food\u00a0Facts', own_food: 'vlastní potravina' };
/** Is everything in it known from packages? */
export const isMeasured = ({ items }) => items.length > 0 && items.every(({ source }) => source in SOURCES);

/** How much all of it is, as an item; null when nobody knows, or when it is grams and millilitres. */
function weightOf(items) {
  const sum = items.reduce((grams, item) => grams + item.grams, 0);
  return sum > 0 && items.every(({ grams, unit }) => grams > 0 && (unit ?? 'g') === (items[0].unit ?? 'g')) ? { grams: sum, unit: items[0].unit } : null;
}

/**
 * What a meal consists of and its values; `change` leads to where they are
 * changed, `under(position)` may add something to an item, `weigh(position)` is what a tap on it does, if anything.
 */
export function contents(meal, limits, hint, change = null, under = () => null, weigh = () => null) {
  const { items, totals, unknown = [] } = meal;
  // Nothing may look as if it were all.
  const isPartly = isPartlyKnown(meal);
  const weighed = isPartly ? null : weightOf(items);
  const taps = items.map((_, position) => weigh(position));
  return h('section', {},
    h('div', { class: 'heading' }, h('h2', {}, 'Z čeho se to skládá'), change && h('a', { class: 'button link', href: change }, 'Upravit')),
    taps.some(Boolean) && h('p', { class: 'hint' }, 'Nesedí váha? Klepni na ni.'),
    h('ul', { class: 'items' }, items.map((item, position) => {
      const onclick = taps[position];
      const about = [kcal(item.kcal), SOURCES[item.source] ?? basicSource(item)].filter(Boolean).join(', ');
      const parts = [
        h('span', {}, h('strong', {}, item.name), ' ', h('small', {}, onclick ? h('span', { class: 'item-weight' }, measure(item)) : measure(item), `, ${about}`)),
        h('span', { class: 'items-fat' }, fatRange(item, limits), ' ', h('small', {}, 'tuku')),
      ];
      return h('li', {}, onclick ? h('button', { type: 'button', class: 'item-open', 'aria-haspopup': 'dialog', 'data-focus': `weigh-${position}`, onclick }, parts) : parts, under(position));
    }),
    unknown.map((name) => h('li', {}, h('span', {}, h('strong', {}, name), h('small', {}, 'neví se, kolik má tuku a energie')), h('span', { class: 'items-fat' }, '?')))),
    nutritionTable([{ name: weighed ? `Celkem ${measure(weighed)}` : 'Celkem', values: totals, limit: limits?.meal },
      ...(weighed ? [{ name: inHundred(weighed.unit).replace('ve', 'Ve'), values: ofPortion(totals, 100 / weighed.grams) }] : [])], { caption: 'Výživové hodnoty', isPartly }),
    h('p', { class: 'hint' }, hint));
}
