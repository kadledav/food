// Codes of the second step of logging in: six digits of an authenticator app,
// or a recovery code instead of them.

import { ApiError } from './api.js';
import { h } from './dom.js';
import { plural } from './format.js';

const DIGITS = 6;
/** A code is good also half a minute sooner and later, so such clocks are fine. */
const FINE_SECONDS = 30;

/** For the six digits; calls `onfull` as soon as they are there, written, pasted or filled in by the phone. */
export function digitsInput(id, onfull) {
  const input = h('input', { id, name: id, class: 'digits', inputmode: 'numeric', autocomplete: 'one-time-code', required: true, oninput: () => {
    const digits = input.value.replace(/\D/g, '').slice(0, DIGITS);
    // Only when something was removed: the caret would jump to the end.
    if (input.value !== digits) input.value = digits;
    if (digits.length === DIGITS) onfull();
  } });
  return input;
}

/** For what is written on paper, or for either of the two. */
export const recoveryInput = (id, autocomplete = 'off') => h('input', { id, name: id, autocomplete, autocapitalize: 'characters', autocorrect: 'off', spellcheck: 'false', required: true, maxlength: 40 });

/** "asi o 4 minuty", or null when the clocks agree well enough. Which of them is wrong nobody knows. */
function clockWords(serverSeconds) {
  const apart = Math.abs(serverSeconds - Date.now() / 1000);
  if (apart <= FINE_SECONDS) return null;
  const minutes = Math.max(1, Math.round(apart / 60));
  if (minutes >= 60) return 'o\u00a0víc než hodinu';
  return `asi o\u00a0${minutes === 1 ? 'minutu' : plural(minutes, 'minutu', 'minuty', 'minut')}`;
}

/** For whoever has lost the phone and the recovery codes as well. */
export const ALL_LOST = 'Nemáš telefon ani záložní kódy? Druhý krok ti vypne příkaz reset-password na serveru, nebo jiný správce tím, že účtu nastaví nové heslo.';
/** The same where people log in only by Google. */
export const ALL_LOST_BY_GOOGLE = 'Nemáš telefon ani záložní kódy? Druhý krok ti vypne příkaz food google na serveru, nebo jiný správce tím, že ti v\u00a0Účtech znovu napíše adresu tvého Googlu.';
/** For whoever has not turned it on: somebody with their open phone has. */
export const NOT_MINE = 'Zapnul ho někdo jiný? Zná tvoje heslo. Pomůže totéž a\u00a0pak si nastav heslo, které nikdo nezná.';
export const NOT_MINE_BY_GOOGLE = 'Zapnul ho někdo jiný? Pomůže totéž, účet se tím i\u00a0všude odhlásí.';

/**
 * The refusal of a code in words that help. `isRecovery`: it was surely no code
 * of the app; `hasRecovery`: there are recovery codes to use instead.
 */
export function explained(problem, { isRecovery = false, hasRecovery = true } = {}) {
  if (problem.code !== 'wrong_code') return problem;
  const say = (text) => new ApiError(text, problem.status, problem.code);
  if (isRecovery) return say('Záložní kód nesouhlasí, nebo už byl použitý.');
  const clock = clockWords(problem.stored);
  return clock ? say(`Kód nesouhlasí. Hodiny serveru a\u00a0tohoto zařízení se liší ${clock}, kvůli tomu kódy z\u00a0aplikace nemusí platit.${hasRecovery ? ' Záložní kód platí i\u00a0tak.' : ''}`) : problem;
}
