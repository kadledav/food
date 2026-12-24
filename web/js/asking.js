// The sheet for a number of a day, new or to be corrected.

import { h, notice, sheet } from './dom.js';
import { field, form, numberOf } from './form.js';
import { now } from './format.js';

/**
 * Resolves to true when something changed. `stored` {date, …} is one to
 * correct, null for a new one. `input` is the field of the number and `store`
 * gets the day and the number, null for a deletion, as in `dated`. `words` are
 * {add, change, label, hint, stored, waiting, deleted, going}.
 */
export async function askNumber({ stored, input, words, store }) {
  let changed = false;
  const date = h('input', { type: 'date', id: `${input.id}-date`, value: stored?.date ?? now().date, max: now().date, min: '2000-01-01', required: true, disabled: stored !== null });
  await sheet(stored ? words.change : words.add, (close) => {
    const settle = async (value, done, later) => {
      const result = await store(date.value, value);
      if (result === 'refused') return;
      changed = true;
      close();
      notice(result === 'stored' ? done : later);
    };
    return [
      form({ button: 'Uložit', onsubmit: () => settle(numberOf(input.value), words.stored, words.waiting) },
        h('div', { class: 'pair' }, field(words.label, input), field('Den', date)),
        words.hint && h('p', { class: 'hint' }, words.hint)),
      stored && h('button', { type: 'button', class: 'danger', onclick: () => settle(null, words.deleted, words.going) }, 'Smazat'),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ].filter(Boolean);
  });
  return changed;
}
