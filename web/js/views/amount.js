// How much of one food there was: a slider over the estimate, for the thumb
// right after the photo. What it comes to is counted here at once.

import { formerItem, isSoMuch, MOST_GRAMS } from '../amounts.js';
import { ApiError } from '../api.js';
import { asLeft } from '../as-left.js';
import { announce, cancel, confirmed, fill, h, notice, sheet } from '../dom.js';
import { amount, form, numberOf } from '../form.js';
import { kcal, measure, number, typed } from '../format.js';
import { mostFat, status } from '../parts.js';
import { discard, tryAgain } from '../queue.js';
import { hasWeight, setGrams, weightsOnWay, withGrams } from '../weighed.js';

/** [up to so many grams of the estimate, a step of the slider, a step of the buttons] */
const STEPS = [[2, 0.1, 0.1], [30, 1, 1], [150, 5, 5], [1500, 10, 5], [Infinity, 50, 10]];
/** The slider goes from a quarter of the estimate to so many times as much; more can be typed. */
const [LEAST, MOST] = [0.25, 2.5];
const tenths = (value) => Math.round(value * 10) / 10;

/** The slider for food that was estimated to weigh so many `grams`: {least, most, step, fine}. */
function scaleOf(grams) {
  const [, step, fine] = STEPS.find(([most]) => grams < most);
  return { step, fine, least: tenths(Math.max(step, Math.round(grams * LEAST / step) * step)), most: tenths(Math.min(MOST_GRAMS, Math.ceil(grams * MOST / step) * step)) };
}

/** Asks how much of `item` there was, `former` is what it weighed at first. `told(grams)` is what it comes to: {item, meal}, the words about the food and the elements about the whole meal. Resolves to the grams, or null. */
async function askGrams({ item, former, told }) {
  const { least, most, step, fine } = scaleOf(former);
  const inMillilitres = item.unit === 'ml';
  const unit = inMillilitres ? 'ml' : 'g';
  const said = (grams) => `${number(grams)}\u00a0${unit}`;
  const nearest = (grams) => Math.min(most, Math.max(least, tenths(Math.round(grams / step) * step)));
  let grams = item.grams;
  let chosen = null;
  await sheet(`Množství: ${item.name}`, (close, leave) => {
    const [ofItem, ofMeal] = [h('p', { class: 'amount-item', role: 'status' }), h('div', { class: 'amount-meal' })];
    const input = amount('amount-grams', NaN, { unit: inMillilitres ? null : 'g', 'aria-label': inMillilitres ? 'Mililitry' : 'Gramy' });
    const slider = h('input', { type: 'range', class: 'amount-slider', min: least, max: most, step, 'aria-label': 'Množství' });
    const isAmount = () => grams > 0 && grams <= MOST_GRAMS;
    const draw = () => {
      if (!isAmount()) {
        // Of no number there is nothing to say, and the last words were about another one.
        ofItem.textContent = '\u00a0';
        return;
      }
      slider.value = nearest(grams);
      slider.setAttribute('aria-valuetext', said(grams));
      const now = told(grams);
      const place = slider.getBoundingClientRect().top;
      ofItem.textContent = now.item;
      fill(ofMeal, now.meal);
      // With large text the sheet is scrolled, and what changes over the slider must not move it from under the thumb.
      slider.closest('.sheet-panel')?.scrollBy({ top: slider.getBoundingClientRect().top - place, behavior: 'instant' });
    };
    const set = (value) => {
      grams = value;
      input.value = typed(grams);
      draw();
    };
    slider.addEventListener('input', () => {
      const value = tenths(Number(slider.value));
      // The place of the estimate is the estimate itself, though it may lie between two steps.
      set(value === nearest(former) ? former : value);
    });
    input.addEventListener('input', () => {
      grams = numberOf(input);
      draw();
    });
    const button = (sign, name, next) => {
      const element = h('button', { type: 'button', class: 'icon-button', 'aria-label': `${name} ${said(fine)}` }, sign);
      // Not by `h`, which takes quick taps for one: here each of them counts.
      element.addEventListener('click', () => { if (isAmount()) set(tenths(Math.min(MOST_GRAMS, Math.max(Math.min(grams, fine), next(grams / fine) * fine)))); });
      return element;
    };
    const less = button('−', 'Ubrat', (steps) => Math.ceil(tenths(steps) - 1));
    const more = button('+', 'Přidat', (steps) => Math.floor(tenths(steps) + 1));
    const mark = h('i', { 'aria-hidden': 'true' });
    mark.style.setProperty('--at', (nearest(former) - least) / (most - least));
    set(grams);
    const controls = form({ button: 'Uložit', onsubmit: () => {
      if (!isAmount()) {
        input.focus();
        throw new ApiError(`Napiš číslo větší než nula, nejvýš ${said(MOST_GRAMS)}.`, 422);
      }
      chosen = grams;
      close();
    } },
    ofItem,
    h('div', { class: 'amount-exact' }, less, h('span', {}, input, h('span', { 'aria-hidden': 'true' }, unit)), more),
    h('div', { class: 'amount-scale' }, slider, mark));
    // Once the sheet is open.
    queueMicrotask(() => controls.scrollIntoView({ block: 'nearest', behavior: 'instant' }));
    return [ofMeal, controls, cancel(leave)];
  }, { mayLeave: () => grams === item.grams || confirmed('Zahodit změnu?', 'Množství zůstane, jaké bylo.', 'Zahodit', 'Nechat') });
  return chosen;
}

/**
 * The ways to another weight of the foods of a meal. `shown()` gives the entry as the
 * server has it, `effect(entry)` the elements that say what the whole meal comes
 * to, `mayChange()` whether it can be changed now. Returns {open, back, news}.
 */
export function amounts({ shown, effect, mayChange }) {
  const save = async (entry, position, grams) => {
    const { name, unit } = entry.items[position];
    const isSafe = await setGrams(entry, position, grams);
    announce(`${name}: ${measure({ grams, unit })}.`);
    if (!isSafe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se to zapíše.');
  };
  const formerGrams = (entry, position) => formerItem(entry, position).grams * entry.portion;

  const ask = async (position) => {
    // What the person sees now is what the change is about, whatever comes meanwhile.
    const entry = shown();
    const left = asLeft(entry);
    const { items } = left;
    const grams = await askGrams({
      item: items[position], former: formerGrams(entry, position),
      told: (wanted) => {
        const now = wanted === items[position].grams ? left : withGrams(left, position, wanted);
        const item = now.items[position];
        return { item: `${kcal(item.kcal)}, ${mostFat(item)} tuku`, meal: effect(now) };
      },
    });
    if (grams !== null) await save(entry, position, grams);
  };

  return {
    /** What a tap on the food at `position` does, null where its weight is not known or cannot be changed now. */
    open: (position) => (mayChange() && hasWeight(asLeft(shown()), position) ? () => ask(position) : null),
    /** The way back to what it was at first, null when it is so. */
    back: (position) => {
      const entry = shown();
      const now = asLeft(entry).items[position];
      if (!mayChange() || !hasWeight(asLeft(entry), position)) return null;
      const grams = formerGrams(entry, position);
      return !isSoMuch(entry, grams / entry.portion, now.grams / entry.portion) && h('div', { class: 'remembered' },
        h('p', {}, `Původně ${measure({ grams, unit: now.unit })}`),
        h('span', { class: 'written-actions' }, h('button', { type: 'button', class: 'link', 'data-focus': `former-${position}`, 'aria-label': `Vrátit množství: ${now.name}`, onclick: () => save(entry, position, grams) }, 'Vrátit')));
    },
    /** What the person should know about changes on their way. */
    news: () => weightsOnWay(shown()).map(({ key, name, state, problem, ...item }) => h('section', {},
      h('p', {}, `${name}: ${measure(item)}`),
      status(state === 'refused' ? 'missing' : 'sending', problem ?? 'Odesílá se dlouho, asi je slabý signál'),
      h('div', { class: 'actions' }, state === 'refused'
        ? h('button', { type: 'button', class: 'link', onclick: () => discard(key) }, 'Zahodit')
        : h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Zkusit znovu')))),
  };
}
