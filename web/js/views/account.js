// The screens before the diary: the first account and the login.

import { logIn, setUp } from '../api.js';
import { h } from '../dom.js';
import { field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';

const text = (id, attrs) => h('input', { id, name: id, required: true, ...attrs });
const nameField = () => text('username', { autocomplete: 'username', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', maxlength: 40 });

/** `expired`: nobody has logged out here, so the person should know why it asks. */
export function login(done, { expired }) {
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'current-password' });
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    // A stranger may be reading it: nothing about what the phone keeps.
    expired && h('p', { class: 'message' }, 'Přihlášení vypršelo. Přihlas se znovu, nic se neztratilo.'),
    form({ button: 'Přihlásit', busy: 'Přihlašuju…', onsubmit: async () => { await logIn(name.value, password.value); await done(); } },
      field('Jméno', name),
      field('Heslo', password)));
}

export function firstAccount(done) {
  const code = text('code', { autocomplete: 'one-time-code', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'new-password', ...NEW_PASSWORD });
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    h('p', {}, 'Založ první účet. Bude to účet správce.'),
    form({ button: 'Založit účet', busy: 'Zakládám…', onsubmit: async () => { await setUp(code.value, name.value, password.value); await done(); } },
      field('Kód', code, 'Aplikace ho při startu vypsala do logu serveru.'),
      field('Jméno', name),
      field('Heslo', password, PASSWORD_RULE)));
}
