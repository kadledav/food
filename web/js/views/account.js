// The screens before the diary: the first account and the login.

import { logIn, setUp } from '../api.js';
import { h } from '../dom.js';
import { field, form } from '../form.js';
import { unsentWords } from '../format.js';
import { countUnsent } from '../queue.js';

const text = (id, attrs) => h('input', { id, name: id, required: true, ...attrs });
const nameField = () => text('username', { autocomplete: 'username', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', maxlength: 40 });

export async function login(done) {
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'current-password' });
  const waiting = unsentWords(await countUnsent({ anybody: true }));
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    waiting && h('p', { class: 'message' }, `V telefonu čeká na odeslání: ${waiting}. Odešle se po přihlášení.`),
    form({ button: 'Přihlásit', busy: 'Přihlašuju…', onsubmit: async () => { await logIn(name.value, password.value); await done(); } },
      field('Jméno', name),
      field('Heslo', password)));
}

export function firstAccount(done) {
  const code = text('code', { autocomplete: 'one-time-code', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'new-password', minlength: 8, maxlength: 200 });
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    h('p', {}, 'Založ první účet. Bude to účet správce.'),
    form({ button: 'Založit účet', busy: 'Zakládám…', onsubmit: async () => { await setUp(code.value, name.value, password.value); await done(); } },
      field('Kód', code, 'Aplikace ho při startu vypsala do logu serveru.'),
      field('Jméno', name),
      field('Heslo', password, 'Aspoň 8 znaků.')));
}
