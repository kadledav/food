// How much of one food there was: a slider over the estimate, for the thumb
// right after the photo. What it comes to is counted here at once.

import { formerItem, isSameFood, isSoMuch, mostGrams, placeOf } from '../amounts.js';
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
const GONE = 'Jídlo se mezitím změnilo. Zavři to a\u00a0podívej se na něj.';
const tenths = (value) => Math.round(value * 10) / 10;

/** The slider for food that was estimated to weigh so many `grams`, of which there may be `limit`: {least, most, step, fine}. */
function scaleOf(grams, limit) {
  const [, step, fine] = STEPS.find(([most]) => grams < most);
  return { step, fine, least: tenths(Math.max(step, Math.round(grams * LEAST / step) * step)), most: tenths(Math.min(limit, Math.ceil(grams * MOST / step) * step)) };
}

/**
 * Asks how much of `food` there was. The sheet is about that food for as long as it is open: `look()` gives it as it
 * is now, {grams, former, limit, told}, and null when there is another one. `former` is what it weighed at first and
 * `told(grams)` what so much of it comes to: {item, meal}, the words about the food and the elements about the whole
 * meal. `opened` gets what to call when the meal has changed, `save(grams)` what the person has confirmed.
 */
async function askGrams({ food, look, opened, save }) {
  const inMillilitres = food.unit === 'ml';
  const unit = inMillilitres ? 'ml' : 'g';
  const said = (grams) => `${number(grams)}\u00a0${unit}`;
  let now = look();
  let scale = scaleOf(now.former, now.limit);
  let { grams } = now;
  /** Has the person said a weight? Until then the sheet shows the present one. */
  let isSaid = false;
  const nearest = (value) => Math.min(scale.most, Math.max(scale.least, tenths(Math.round(value / scale.step) * scale.step)));
  await sheet(`Množství: ${food.name}`, (close, leave) => {
    const [ofItem, ofMeal] = [h('p', { class: 'amount-item', role: 'status' }), h('div', { class: 'amount-meal' })];
    const input = amount('amount-grams', NaN, { unit: inMillilitres ? null : 'g', 'aria-label': inMillilitres ? 'Mililitry' : 'Gramy' });
    const slider = h('input', { type: 'range', class: 'amount-slider', 'aria-label': 'Množství' });
    const isAmount = () => grams > 0 && grams <= now.limit;
    const say = (text) => { if (ofItem.textContent !== text) ofItem.textContent = text; };
    const draw = () => {
      if (!now) {
        say(GONE);
        fill(ofMeal);
        return;
      }
      if (!isAmount()) {
        // Of no number there is nothing to say, and the last words were about another one.
        say('\u00a0');
        return;
      }
      slider.value = nearest(grams);
      slider.setAttribute('aria-valuetext', said(grams));
      const { item, meal } = now.told(grams);
      const place = slider.getBoundingClientRect().top;
      say(item);
      fill(ofMeal, meal);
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
      isSaid = true;
      // The place of the estimate is the estimate itself, though it may lie between two steps.
      set(value === nearest(now.former) ? now.former : value);
    });
    input.addEventListener('input', () => {
      isSaid = true;
      grams = numberOf(input);
      draw();
    });
    const button = (sign, next) => {
      const element = h('button', { type: 'button', class: 'icon-button' }, sign);
      // Not by `h`, which takes quick taps for one: here each of them counts.
      element.addEventListener('click', () => {
        if (!isAmount()) return;
        isSaid = true;
        set(tenths(Math.min(now.limit, Math.max(Math.min(grams, scale.fine), next(grams / scale.fine) * scale.fine))));
      });
      return element;
    };
    const less = button('−', (steps) => Math.ceil(tenths(steps) - 1));
    const more = button('+', (steps) => Math.floor(tenths(steps) + 1));
    const mark = h('i', { 'aria-hidden': 'true' });
    const measureUp = () => {
      scale = scaleOf(now.former, now.limit);
      Object.assign(slider, { min: scale.least, max: scale.most, step: scale.step });
      less.setAttribute('aria-label', `Ubrat ${said(scale.fine)}`);
      more.setAttribute('aria-label', `Přidat ${said(scale.fine)}`);
      mark.style.setProperty('--at', (nearest(now.former) - scale.least) / (scale.most - scale.least));
    };
    measureUp();
    set(grams);
    const renew = () => {
      now = look();
      for (const control of [slider, input, less, more]) control.disabled = !now;
      if (now) measureUp();
      // What the person has said holds, and what it comes to is told anew.
      if (now && !isSaid) set(now.grams);
      else draw();
    };
    opened(renew);
    const controls = form({ button: 'Uložit', onsubmit: () => {
      // The meal may have changed while the button was being tapped.
      renew();
      if (!now) throw new ApiError(GONE, 409);
      if (!isAmount()) {
        input.focus();
        throw new ApiError(`Napiš číslo větší než nula, nejvýš ${said(now.limit)}.`, 422);
      }
      save(grams);
      close();
    } },
    ofItem,
    h('div', { class: 'amount-exact' }, less, h('span', {}, input, h('span', { 'aria-hidden': 'true' }, unit)), more),
    h('div', { class: 'amount-scale' }, slider, mark));
    // Once the sheet is open.
    queueMicrotask(() => controls.scrollIntoView({ block: 'nearest', behavior: 'instant' }));
    return [ofMeal, controls, cancel(leave)];
  }, { mayLeave: () => !now || grams === now.grams || confirmed('Zahodit změnu?', 'Množství zůstane, jaké bylo.', 'Zahodit', 'Nechat') });
}

/**
 * The ways to another weight of the foods of a meal. `shown()` gives the entry as the
 * server has it, `effect(entry, position)` the elements that say what the whole meal comes
 * to when the food at `position` weighs that, `mayChange()` whether it can be changed now, `moved()` the
 * error when the food that was tapped is not there any more. Returns {open, back, news, follow}.
 */
export function amounts({ shown, effect, mayChange, moved }) {
  let follow = null;
  const weightAt = (position) => ({ grams: asLeft(shown()).items[position].grams, portion: shown().portion });
  const save = async (position, grams, seen) => {
    const { name, unit } = shown().items[position];
    const isSafe = await setGrams(shown(), position, grams, seen);
    announce(`${name}: ${measure({ grams, unit })}.`);
    if (!isSafe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se to zapíše.');
  };
  const formerGrams = (entry, position) => formerItem(entry, position).grams * entry.portion;

  /** Where the food is now that was drawn at `position` of the meal `drawn`: that is what a tap is about. */
  const placeNow = (drawn, position) => {
    const place = placeOf(drawn, position, asLeft(shown()));
    if (place === null) throw moved();
    return place;
  };

  const ask = async (position) => {
    const before = asLeft(shown());
    const food = before.items[position];
    // All that it weighed while the person was looking.
    const seen = [];
    const look = () => {
      const left = asLeft(shown());
      const item = left.items[position];
      if (!item || placeOf(before, position, left) !== position || !hasWeight(left, position) || !isSameFood(food, item)) return null;
      const weight = weightAt(position);
      if (!seen.some(({ grams, portion }) => grams === weight.grams && portion === weight.portion)) seen.push(weight);
      return {
        grams: item.grams, former: formerGrams(shown(), position), limit: mostGrams(left),
        told: (wanted) => {
          const now = wanted === item.grams ? left : withGrams(left, position, wanted);
          const eaten = now.items[position];
          return { item: `${kcal(eaten.kcal)}, ${mostFat(eaten)} tuku`, meal: effect(now, position) };
        },
      };
    };
    let saving = null;
    await askGrams({ food, look, opened: (draw) => { follow = draw; }, save: (grams) => { saving = save(position, grams, seen); } });
    follow = null;
    await saving;
  };

  return {
    /** What a tap on the food at `position` does, null where its weight is not known or cannot be changed now. */
    open: (position) => {
      const drawn = asLeft(shown());
      return mayChange() && hasWeight(drawn, position) ? () => ask(placeNow(drawn, position)) : null;
    },
    /** To be called whenever the meal or its day has changed. */
    follow: () => follow?.(),
    /** The way back to what it was at first, null when it is so. */
    back: (position) => {
      const drawn = asLeft(shown());
      const now = drawn.items[position];
      if (!mayChange() || !hasWeight(drawn, position)) return null;
      const grams = formerGrams(shown(), position);
      const takeBack = ({ currentTarget }) => {
        const place = placeNow(drawn, position);
        // This button goes away, and the focus would be lost with it.
        currentTarget.closest('li').querySelector(`[data-focus="weigh-${position}"]`).focus({ preventScroll: true });
        return save(place, grams, [weightAt(place)]);
      };
      return !isSoMuch(grams, now.grams) && h('div', { class: 'remembered' },
        h('p', {}, `Původně ${measure({ grams, unit: now.unit })}`),
        h('span', { class: 'written-actions' }, h('button', { type: 'button', class: 'link', 'data-focus': `former-${position}`, 'aria-label': `Vrátit množství: ${now.name}`, onclick: takeBack }, 'Vrátit')));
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
