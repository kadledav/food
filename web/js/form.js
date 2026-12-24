// Fields with labels and forms with one button.

import { ApiError, LoginNeeded } from './api.js';
import { h } from './dom.js';
import { parsed, plural, typed } from './format.js';

/** For a field where a password is made; one made before may be shorter. */
export const NEW_PASSWORD = { minlength: 12, maxlength: 200 };
export const PASSWORD_RULE = 'Aspoň 12 znaků, třeba čtyři slova za sebou. Ne jméno ani běžné heslo.';

/** A labelled field; `hint` stands under it. */
export function field(label, input, hint) {
  const id = input.id || `field-${label}`;
  input.id = id;
  return h('div', { class: 'field' },
    h('label', { for: id }, label),
    input,
    hint && h('p', { class: 'hint' }, hint));
}

/** What to say about a text that the server would not take, else null. A field must never cut it: what is missing at the end is not seen. */
export const tooLong = (text, longest) => (text.length > longest
  ? `Text je moc dlouhý, o\u00a0${plural(text.length - longest, 'znak', 'znaky', 'znaků')}. Zkrať ho.` : null);

const MOVES = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'];
/**
 * The first thing written or deleted after the field was entered replaces all
 * of it, a second tap places the caret to correct one digit. The selection only
 * shows it: Safari loses the one made on focus when the tap ends, so the new
 * number does not rely on it.
 */
function rewrites(input) {
  let whole = false;
  /** The page may enter the field itself, and that is no tap. */
  let tapped = false;
  const select = () => { if (whole) input.select(); };
  const keep = () => { whole = false; };
  /** Done here when the selection is lost: what the browser would do belongs to the lost one. */
  const replace = (event, text) => {
    if (!whole) return;
    whole = false;
    if (input.selectionStart === 0 && input.selectionEnd === input.value.length) return;
    event.preventDefault();
    input.value = text.trim().slice(0, input.maxLength);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  };
  input.addEventListener('focus', () => {
    whole = true;
    select();
  });
  input.addEventListener('blur', () => {
    keep();
    tapped = false;
  });
  input.addEventListener('pointerdown', () => {
    if (tapped) keep();
    tapped = true;
  });
  input.addEventListener('click', () => {
    select();
    setTimeout(select);
  });
  input.addEventListener('keydown', (event) => {
    const { key, metaKey, ctrlKey } = event;
    if (MOVES.includes(key)) keep();
    // With the caret in front there is nothing to delete, so nothing else tells about it.
    else if (['Backspace', 'Delete'].includes(key)) replace(event, '');
    else if (key.length === 1 && !metaKey && !ctrlKey) replace(event, key);
  });
  input.addEventListener('paste', (event) => replace(event, event.clipboardData.getData('text/plain')));
  // A keyboard that does not name its keys. Safari gives no text when the field is full.
  input.addEventListener('beforeinput', (event) => { if (event.data) replace(event, event.data); });
}

/** An input for a decimal number, with the keyboard of numbers. */
export function amount(id, value, attrs = {}) {
  const input = h('input', { id, inputmode: 'decimal', maxlength: 7, autocomplete: 'off', value: Number.isFinite(value) ? typed(value) : '', ...attrs });
  rewrites(input);
  return input;
}
/** What is written in it, NaN when it is no number. */
export const numberOf = parsed;

/** One of a few `options` [[value, label]], as buttons of a radio group. Returns {element, read}. */
export function choice(name, title, options, value, onchange = () => {}) {
  const inputs = options.map(([key]) => h('input', { type: 'radio', name, value: key, checked: key === value, class: 'visually-hidden', onchange }));
  return {
    element: h('fieldset', { class: 'one-of' }, h('legend', {}, title),
      h('div', { class: 'choices' }, options.map(([, label], index) => h('label', {}, inputs[index], h('span', {}, label))))),
    read: () => inputs.find((input) => input.checked)?.value ?? null,
  };
}

/**
 * A form with one button; a refusal is shown above it, or at the input that
 * `culprit(problem)` returns. `quiet` is for a side matter. A long form has the
 * button always at hand, in the bar next to `back`.
 */
export function form({ button, onsubmit, busy = button, quiet = false, back = null, culprit = () => null }, ...fields) {
  const error = h('p', { class: 'error', role: 'alert' });
  let blamed = null;
  const blame = (input, message) => {
    const note = h('p', { class: 'error', id: 'blame', role: 'alert' }, message);
    input.after(note);
    input.setAttribute('aria-invalid', 'true');
    input.setAttribute('aria-errormessage', note.id);
    input.focus();
    blamed = () => {
      note.remove();
      input.removeAttribute('aria-invalid');
      input.removeAttribute('aria-errormessage');
      blamed = null;
    };
  };
  const submit = h('button', { class: !quiet && 'primary', type: 'submit' }, button);
  return h('form', {
    onsubmit: async () => {
      error.textContent = '';
      blamed?.();
      submit.textContent = busy;
      submit.setAttribute('aria-busy', 'true');
      try {
        await onsubmit();
      } catch (problem) {
        if (!(problem instanceof ApiError) || problem instanceof LoginNeeded) throw problem;
        const input = culprit(problem);
        if (input) blame(input, problem.message);
        else error.textContent = problem.message;
      } finally {
        submit.textContent = button;
        submit.removeAttribute('aria-busy');
      }
    },
  }, fields, back ? h('div', { class: 'bar form-bar' }, error, back, submit) : [error, submit]);
}
