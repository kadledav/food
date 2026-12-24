// What was read from the photo of a nutrition table, for one look at the
// package before it is remembered.

import { fill, h } from '../dom.js';
import { inHundred, kcal, number, tied } from '../format.js';

const ROWS = [
  ['Energie', 'kcal'], ['Tuky', 'fat'], ['z toho nasycené', 'saturated_fat', true], ['Sacharidy', 'carbs'], ['z toho cukry', 'sugars', true],
  ['Vláknina', 'fiber'], ['Bílkoviny', 'protein'], ['Sůl', 'salt'],
];
/** In the order of the package, so that the eye goes down both at once. */
export function tableOfValues({ per_100: values, unit, missing }) {
  const most = values.fat_high > values.fat ? `, možná až\u00a0${number(values.fat_high)}\u00a0g` : '';
  const said = (name) => (values[name] == null ? 'nepřečteno' : name === 'kcal' ? kcal(values.kcal) : `${number(values[name])}\u00a0g${name === 'fat' ? most : ''}`);
  const known = ROWS.filter(([, name]) => values[name] != null || missing.includes(name));
  return h('table', { class: 'package-values' },
    h('caption', {}, `Přečteno z\u00a0fotky, ${inHundred(unit)}`),
    h('tbody', {}, known.map(([label, name, isPart]) => h('tr', { class: isPart ? 'within' : name === 'fat' && 'main' }, h('th', { scope: 'row' }, label), h('td', {}, said(name))))));
}

/** The section with the values and, when the photo does not say it, the name; `href` leads to where they are put right. */
export function checking({ href }) {
  const name = h('input', { id: 'checked-name', maxlength: 100, autocomplete: 'off', enterkeyhint: 'done' });
  const naming = h('div', { class: 'field', hidden: true }, h('label', { for: name.id }, 'Jak se to jmenuje?'), name);
  const values = h('div', { class: 'checked-values' });
  return {
    element: h('section', { class: 'checking', hidden: true },
      h('div', { class: 'heading' }, h('h2', {}, 'Sedí to s\u00a0obalem?'), h('a', { class: 'button link', href }, 'Opravit')),
      naming, values),
    draw(product) {
      naming.hidden = Boolean(product.name);
      // What may be wrong is read before the values, not after the button.
      fill(values, product.doubts.length > 0 && h('div', { class: 'doubts' }, product.doubts.map(({ message }) => h('p', {}, tied(message)))), tableOfValues(product));
    },
    /** The name of the product, null when the person has not said it yet: then they are led to it. */
    nameOf(product) {
      if (product.name) return product.name;
      if (!name.value.trim()) name.focus();
      return name.value.trim() || null;
    },
  };
}
