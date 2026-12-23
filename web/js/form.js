// Fields with labels and forms with one button.

import { ApiError, LoginNeeded } from './api.js';
import { h } from './dom.js';

/** A labelled field; `hint` stands under it. */
export function field(label, input, hint) {
  const id = input.id || `field-${label}`;
  input.id = id;
  return h('div', { class: 'field' },
    h('label', { for: id }, label),
    input,
    hint && h('p', { class: 'hint' }, hint));
}

/** A form with one button; a refusal is shown above it. `quiet` is for a side matter. */
export function form({ button, onsubmit, busy = button, quiet = false }, ...fields) {
  const error = h('p', { class: 'error', role: 'alert' });
  const submit = h('button', { class: !quiet && 'primary', type: 'submit' }, button);
  return h('form', {
    onsubmit: async () => {
      error.textContent = '';
      submit.textContent = busy;
      submit.setAttribute('aria-busy', 'true');
      try {
        await onsubmit();
      } catch (problem) {
        if (!(problem instanceof ApiError) || problem instanceof LoginNeeded) throw problem;
        error.textContent = problem.message;
      } finally {
        submit.textContent = button;
        submit.removeAttribute('aria-busy');
      }
    },
  }, fields, error, submit);
}
