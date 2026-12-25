// Products of Open Food Facts under a field where a food is looked for: one
// button, then what was found. The same wherever a food is looked for.

import { ApiError, LoginNeeded } from '../api.js';
import { withAccents } from '../basic-foods.js';
import { fill, h } from '../dom.js';
import { inHundred, kcal, number, plural, tied } from '../format.js';
import { creditLine } from '../parts.js';
import { find, foundFor, isOn, isSame, isSearchable } from '../products.js';
import { untouched } from '../touch.js';

/** The server gives no more of them, so there may be others. */
const MOST = 20;

const inGrams = (value) => `${number(value)}\u00a0g`;

const marked = (text) => h('span', { class: 'unknown-value' }, text);

/** The fat first, as everywhere; what nobody knows is said, never a zero. */
function valuesOf({ unit, per_100: { fat, fat_high: high, kcal: energy } }) {
  if (fat === null) return [marked(energy === null ? 'hodnoty nejsou uvedené' : 'tuk není uvedený'), energy !== null && `, ${kcal(energy)} ${inHundred(unit)}`];
  const said = `${inGrams(fat)} tuku${high > fat ? ` (možná až ${inGrams(high)})` : ''}`;
  return energy === null ? `${said} ${inHundred(unit)}, energie není uvedená` : `${said}, ${kcal(energy)} ${inHundred(unit)}`;
}

/** Why there is nothing, with the word that was probably meant. */
function nothing({ message }, text) {
  const meant = withAccents(text);
  return meant ? `${message} Možná hledáš „${meant}“.` : message;
}

/**
 * `choose(product)` gets the one that was tapped; what it throws is said here.
 * Returns {element, follow, ask, state}: `follow(text)` is to be called with what is in the
 * field, always when it changes. `ask()` does what the button does, when it is
 * there. `state()` is 'searching', 'found' or null; `changed()` is called when it
 * may be another one. Until `signal` ends it watches the connection.
 */
export function productSearch({ choose, signal, changed = () => {} }) {
  let text = '';
  /** What is just being looked for, null when nothing. */
  let asked = null;
  /** The code of the one that was tapped. */
  let opening = null;
  let failure = null;
  const said = h('p', { class: 'hint', role: 'status', tabindex: -1 });
  const body = h('div', { class: 'found-products' });
  const element = h('section', { class: 'products', 'aria-label': 'Výrobky z\u00a0obchodu', hidden: true }, said, body);

  /** Runs `work`; when it goes wrong, it is said and can be tried again. */
  const attempt = async (work) => {
    failure = null;
    draw();
    try {
      return await work();
    } catch (problem) {
      if (!(problem instanceof ApiError) || problem instanceof LoginNeeded) throw problem;
      return { message: problem.message };
    }
  };
  const search = async () => {
    const wanted = text;
    asked = wanted;
    changed();
    const { message } = await attempt(() => find(wanted));
    if (asked === wanted) asked = null;
    changed();
    if (!isSame(wanted, text)) return;
    if (!foundFor(wanted)) failure = message;
    draw();
    // The button is gone, or the keyboard is to go away from what was found.
    said.focus({ preventScroll: true });
  };
  const open = async (product) => {
    opening = product.code;
    const failed = await attempt(() => choose(product));
    opening = null;
    failure = failed?.message ?? null;
    draw();
  };

  const row = (product) => h('li', {}, h('button', { type: 'button', class: 'again', 'data-focus': `product-${product.code}`, onclick: () => open(product) },
    h('strong', {}, tied(product.name)),
    h('small', {}, product.code === opening ? 'Načítám…' : [valuesOf(product), product.quantity && `, ${tied(`balení\u00a0${product.quantity}`)}`])));

  const state = () => {
    if (!isOn() || !isSearchable(text)) return null;
    if (asked !== null && isSame(asked, text)) return 'searching';
    return foundFor(text)?.products.length > 0 ? 'found' : null;
  };
  const canAsk = () => isOn() && isSearchable(text) && !foundFor(text) && state() !== 'searching' && navigator.onLine;

  const draw = () => {
    element.hidden = !isOn() || !isSearchable(text);
    if (element.hidden) return;
    const answer = foundFor(text);
    const isBusy = state() === 'searching';
    const count = answer?.products.length ?? 0;
    // Only what is new is read out by a screen reader.
    const words = failure ?? (isBusy ? 'Hledám výrobky…' : count > 0 ? `${plural(count, 'nalezený výrobek', 'nalezené výrobky', 'nalezených výrobků')}${count >= MOST ? '. Když tu ten tvůj není, napiš ho přesněji.' : ''}` : answer ? nothing(answer, text) : '');
    if (said.textContent !== words) said.textContent = words;
    said.classList.toggle('hint', failure === null);
    const isOffline = !navigator.onLine;
    fill(body,
      count > 0 && h('ul', { class: 'again-list' }, answer.products.map(row)),
      count > 0 && creditLine(answer.credit),
      !answer && !isBusy && h('div', { class: 'ask-products' },
        h('button', { type: 'button', 'data-focus': 'products', disabled: isOffline, 'aria-describedby': 'products-where', onclick: search }, 'Hledat výrobky'),
        h('p', { class: 'hint', id: 'products-where' }, isOffline ? 'Výrobky jdou hledat jen s\u00a0připojením.' : 'Pošle napsaná slova do Open Food Facts.')));
  };
  for (const type of ['online', 'offline']) addEventListener(type, () => untouched().then(draw), { signal });
  return {
    element,
    state,
    ask: () => { if (canAsk()) search(); },
    follow: (typed) => {
      if (typed !== text) failure = null;
      text = typed;
      draw();
    },
  };
}
