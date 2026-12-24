// The screens before the diary: the first account and the login.

import { logIn, setUp } from '../api.js';
import { confirmed, fill, h } from '../dom.js';
import { field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';
import { ALL_LOST, digitsInput, explained, recoveryInput } from '../one-time.js';

/** Who needed a recovery code may have lost a phone that is still logged in. */
async function askAboutPhone() {
  if (await confirmed('Ztracený telefon?', 'Změň heslo, tím se odhlásí.', 'Změnit heslo', 'Teď ne', { isDanger: false })) location.hash = '#/nastaveni/heslo';
}

const text = (id, attrs) => h('input', { id, name: id, required: true, ...attrs });
const nameField = () => text('username', { autocomplete: 'username', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', maxlength: 40 });

/** `expired`: nobody has logged out here, so the person should know why it asks. */
export function login(done, { expired }) {
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'current-password' });
  const first = form({ button: 'Přihlásit', busy: 'Přihlašuju…', onsubmit: async () => {
    try {
      await logIn(name.value, password.value);
    } catch (problem) {
      if (problem.code !== 'code_needed') throw problem;
      askForCode();
      return;
    }
    await done();
  } },
  field('Jméno', name),
  field('Heslo', password));
  const second = h('div', { class: 'more-fields' });

  /** The name and the password stay in the page, only hidden: they are sent again with the code. */
  const askForCode = (isRecovery = false) => {
    const code = isRecovery ? recoveryInput('recovery') : digitsInput('code', () => sending.requestSubmit());
    const sending = form({ button: 'Přihlásit', busy: 'Přihlašuju…', onsubmit: async () => {
      try {
        await logIn(name.value, password.value, code.value);
      } catch (problem) {
        // The digits are of no use any more; what was copied from a paper may have one mistake.
        if (problem.code === 'wrong_code' && !isRecovery) {
          code.value = '';
          code.focus();
        }
        throw explained(problem, { isRecovery });
      }
      await done();
      if (isRecovery) await askAboutPhone();
    } }, isRecovery
      ? field('Záložní kód', code, 'Jeden z\u00a0těch, které aplikace ukázala při zapnutí druhého kroku. Každý platí jednou.')
      : field('Kód z\u00a0aplikace', code, 'Šest číslic z\u00a0Hesel v\u00a0telefonu, nebo z\u00a0jiné aplikace na kódy.'));
    const back = () => {
      fill(second);
      first.hidden = false;
      password.focus();
    };
    first.hidden = true;
    fill(second, sending, h('div', { class: 'actions' },
      h('button', { type: 'button', class: 'link', onclick: () => askForCode(!isRecovery) }, isRecovery ? 'Mám kód z\u00a0aplikace' : 'Nemám telefon'),
      h('button', { type: 'button', class: 'link', onclick: back }, 'Zpět')),
    isRecovery && h('p', { class: 'hint' }, ALL_LOST));
    code.focus();
  };

  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    // A stranger may be reading it: nothing about what the phone keeps.
    expired && h('p', { class: 'message' }, 'Přihlášení vypršelo. Přihlas se znovu, nic se neztratilo.'),
    first,
    second);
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
