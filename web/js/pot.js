// What came out of a pot: for how many portions it is and what all of it weighs.

import { ApiError } from './api.js';
import { h } from './dom.js';
import { amount, field, numberOf } from './form.js';

/** What people cook for, one tap each. */
const USUAL = [2, 3, 4, 5, 6];

/**
 * Fields for {portions, cooked_grams}, either may be null. `changed` is called
 * after each change. With `isRead` somebody else than the person has said the
 * weight. Returns {element, weighing, portions, read, state, forgetWeight}:
 * `weighing` is the field that nobody has to fill in, for a place further down.
 */
export function potField({ portions, cooked_grams: cooked }, { changed, isRead = false }) {
  const count = amount('pot-portions', portions, { unit: 'portions', maxlength: 3, inputmode: 'numeric' });
  const weight = amount('pot-grams', cooked, { unit: 'g' });
  const buttons = USUAL.map((size) => h('button', { type: 'button', onclick: () => { count.value = String(size); draw(); changed(); } }, String(size)));
  const read = () => {
    const value = numberOf(count);
    return Number.isInteger(value) && value > 0 ? value : null;
  };
  const draw = () => buttons.forEach((button, index) => button.setAttribute('aria-pressed', String(USUAL[index] === read())));
  draw();
  count.addEventListener('input', () => { draw(); changed(); });
  /** Does the weight belong to what is in the pot now? */
  let isWeighed = true;
  weight.addEventListener('input', () => { isWeighed = true; });
  const element = h('section', { class: 'pot' },
    // Asked only when nobody has said it.
    portions === null && h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Na kolik porcí to je' }, buttons),
    field('Na kolik porcí to je', count));
  return {
    element,
    weighing: h('section', {}, field('Hotové jídlo váží (g)', weight, isRead && cooked !== null ? 'Přečteno z\u00a0receptu, zkontroluj to.'
      : 'Nemusíš. Zvaž celý hrnec bez nádoby a\u00a0pak půjde psát, kolik gramů to bylo.')),
    /** Null when it is not known yet. */
    portions: read,
    /** Another food weighs something else, unless the weight was filled in after that. */
    forgetWeight: () => {
      if (!isWeighed || weight.value === '') return;
      isWeighed = false;
      weight.value = '';
      weight.placeholder = 'zvaž znovu';
    },
    state: () => ({ portions: read(), cooked_grams: numberOf(weight) > 0 ? numberOf(weight) : null }),
    /** As the server takes it; throws an ApiError when something is missing. */
    read: () => {
      if (read() === null) {
        // The buttons are there for one tap, without the keyboard.
        if (portions === null) element.scrollIntoView({ block: 'center' });
        else count.focus();
        throw new ApiError('Napiš, na kolik porcí to je. Stačí odhad.', 422);
      }
      const heavy = numberOf(weight);
      if (weight.value.trim() !== '' && !(heavy > 0)) {
        weight.focus();
        throw new ApiError('Kolik váží hotové jídlo, zadej jako číslo, nebo to nech prázdné.', 422);
      }
      return { portions: read(), cooked_grams: heavy > 0 ? heavy : null };
    },
  };
}
