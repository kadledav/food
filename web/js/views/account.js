// The screens before the diary: the first account and the login.

import { logIn, setUp, setUpByGoogle, startGoogle } from '../api.js';
import { confirmed, fill, h } from '../dom.js';
import { field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';
import { depart } from '../google.js';
import { ALL_LOST, digitsInput, explained, recoveryInput } from '../one-time.js';

/** Who needed a recovery code may have lost a phone that is still logged in. */
async function askAboutPhone() {
  if (await confirmed('Ztracený telefon?', 'Změň heslo, tím se odhlásí.', 'Změnit heslo', 'Teď ne', { isDanger: false })) location.hash = '#/settings/password';
}

const text = (id, attrs) => h('input', { id, name: id, required: true, ...attrs });
const nameField = () => text('username', { autocomplete: 'username', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', maxlength: 40 });

const byGoogle = (quiet) => form({ button: 'Přihlásit se přes Google', busy: 'Otevírám Google…', quiet, onsubmit: () => depart(startGoogle) });

/**
 * `expired`: nobody has logged out here, so the person should know why it asks.
 * `google`: "also" next to the password, "only" instead of it, undefined for
 * not at all. `stuck`: then no administrator could log in. `told`: what a login
 * by Google has ended with.
 */
export function login(done, { expired, google, stuck, told }) {
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    // A stranger may be reading it: nothing about what the phone keeps.
    expired && h('p', { class: 'message' }, 'Přihlášení vypršelo. Přihlas se znovu, nic se neztratilo.'),
    told && h('p', { class: 'error', role: 'alert' }, told),
    stuck && h('p', { class: 'message' }, 'Přes Google se tu ještě nepřihlásil žádný správce. Jak dovnitř někoho pustit, je v\u00a0logu serveru.'),
    google !== 'only' && byPassword(done),
    google && byGoogle(google === 'also'));
}

function byPassword(done) {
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
  field('Heslo', password, 'Když ho zapomeneš, nové ti nastaví správce.'));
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

  return [first, second];
}

/** `google` as for the login: where it is the only way, the first account has no password. */
export function firstAccount(done, { google, told }) {
  const isOnlyGoogle = google === 'only';
  const code = text('code', { autocomplete: 'one-time-code', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
  const name = nameField();
  const password = text('password', { type: 'password', autocomplete: 'new-password', ...NEW_PASSWORD });
  return h('section', { class: 'account' },
    h('h1', {}, 'Jídelníček'),
    h('p', {}, 'Založ první účet. Bude to účet správce.'),
    told && h('p', { class: 'error', role: 'alert' }, told),
    form(isOnlyGoogle
      ? { button: 'Pokračovat přes Google', busy: 'Otevírám Google…', onsubmit: () => depart(() => setUpByGoogle(code.value, name.value)) }
      : { button: 'Založit účet', busy: 'Zakládám…', onsubmit: async () => { await setUp(code.value, name.value, password.value); await done(); } },
      field('Kód', code, 'Aplikace ho při startu vypsala do logu serveru.'),
      field('Jméno', name),
      isOnlyGoogle
        ? h('p', { class: 'hint' }, 'Google ti pak dá vybrat účet, kterým se sem budeš přihlašovat.')
        : field('Heslo', password, PASSWORD_RULE)));
}
