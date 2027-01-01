// One row at a meal: "Tuk navíc", as its item is called. It is closed until a tap,
// so nobody has to care about it.

import { fatOnWay, MOST_GRAMS, setFat, SPOONS } from '../added-fat.js';
import { ApiError } from '../api.js';
import { announce, cancel, fill, h, icon, notice, sheet } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { number } from '../format.js';
import { status } from '../parts.js';
import { isSame } from '../portion.js';
import { discard, tryAgain } from '../queue.js';

const NAME = 'Tuk navíc';
const EXAMPLES = 'olej, máslo, zálivka';
/** What the person has said, so never "up to". */
const gramsText = (grams) => `${number(grams)}\u00a0g`;

/** Resolves to the grams, or null. */
async function askGrams(before) {
  let chosen = null;
  await sheet(NAME, (close) => {
    const input = amount('fat-grams', before ?? NaN, { unit: 'g', autofocus: true });
    return [
      form({ button: before === null ? 'Přidat' : 'Uložit', onsubmit: () => {
        const written = numberOf(input);
        if (!(written >= 1 && written <= MOST_GRAMS)) throw new ApiError(`Napiš 1 až ${gramsText(MOST_GRAMS)}.`, 422);
        chosen = written;
        close();
      } }, field('Kolik gramů', input, 'V\u00a0celé porci. Lžíce má asi 10\u00a0g.')),
      cancel(close),
    ];
  });
  return chosen;
}

/**
 * Returns {element, update}; `update` takes the entry as the server has it and
 * as the person left it, or null when nothing can be added now. `present()` returns the entry of now: so much of it is
 * wanted, whatever there was.
 */
export function addedFat(present) {
  const element = h('div', {});
  let shown = null;
  let isOpen = false;
  let drawn = '';

  const set = async (grams) => {
    isOpen = false;
    const isSafe = await setFat(present(), grams);
    draw();
    announce(grams === null ? 'Odebráno.' : `Přidáno ${gramsText(grams)} tuku.`);
    if (!isSafe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se to zapíše.');
  };
  const other = async (before) => {
    const grams = await askGrams(before);
    if (grams !== null) await set(grams);
  };

  const wayOf = (way) => [
    status(way.state === 'refused' ? 'missing' : 'sending', way.problem ?? 'Odesílá se dlouho, asi je slabý signál'),
    h('div', { class: 'actions' }, way.state === 'refused'
      ? h('button', { type: 'button', class: 'link', onclick: () => discard(way.key) }, 'Zahodit')
      : h('button', { type: 'button', onclick: () => tryAgain(way.key) }, 'Zkusit znovu')),
  ];

  const row = (known, way, isWhole) => {
    const chip = (isChosen, name, onclick, label) => h('button', { type: 'button', class: 'chip', 'aria-pressed': String(isChosen), 'data-focus': `added-fat-${name}`, onclick }, label);
    const isSpoon = SPOONS.some(([size]) => size === known);
    return h('section', {},
      h('div', { class: 'added-fat-row' },
        h('button', { type: 'button', class: 'added-fat-open', 'aria-expanded': String(isOpen), 'data-focus': 'added-fat', onclick: () => { isOpen = !isOpen; draw(); } },
          h('span', {}, NAME, ' ', known === null ? h('small', {}, EXAMPLES) : h('strong', {}, `${gramsText(known)}${isWhole ? '' : ' v\u00a0celé porci'}`)), icon('open')),
        known !== null && h('button', { type: 'button', class: 'link', 'data-focus': 'added-fat-back', 'aria-label': `Odebrat: ${NAME}`, onclick: () => set(null) }, 'Odebrat')),
      isOpen && h('div', { class: 'choices', role: 'group', 'aria-label': NAME },
        SPOONS.map(([size, name]) => chip(size === known, size, () => set(size === known ? null : size), `${name} ${gramsText(size)}`)),
        chip(known !== null && !isSpoon, 'other', () => other(known), 'Jiné množství')),
      isOpen && h('p', { class: 'hint' }, isWhole ? 'Přičte se k\u00a0odhadu.' : 'Přičte se k\u00a0odhadu. Vyber, kolik ho bylo v\u00a0celé porci.'),
      way && wayOf(way));
  };

  const draw = () => {
    const known = shown?.left.added_fat?.grams ?? null;
    const way = shown && fatOnWay(shown.stored);
    const isWhole = !shown || isSame(shown.left.portion, 1);
    const shape = JSON.stringify([shown !== null, known, way, isWhole, isOpen]);
    if (shape === drawn) return;
    drawn = shape;
    fill(element, shown && row(known, way, isWhole));
  };

  return {
    element,
    update: (stored, left) => {
      shown = stored && { stored, left };
      draw();
    },
  };
}
