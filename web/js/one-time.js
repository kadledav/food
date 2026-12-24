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

/** "asi o 4 minuty napřed", or null when the clocks agree well enough. */
function clockWords(serverSeconds) {
  const ahead = serverSeconds - Date.now() / 1000;
  if (Math.abs(ahead) <= FINE_SECONDS) return null;
  const minutes = Math.max(1, Math.round(Math.abs(ahead) / 60));
  const much = minutes < 60 ? `asi o\u00a0${minutes === 1 ? 'minutu' : plural(minutes, 'minutu', 'minuty', 'minut')}` : 'o\u00a0víc než hodinu';
  return `${much} ${ahead > 0 ? 'napřed' : 'pozadu'}`;
}

/**
 * The refusal of a code in words that help. `isRecovery`: it was surely no code
 * of the app; `hasRecovery`: there are recovery codes to use instead.
 */
export function explained(problem, { isRecovery = false, hasRecovery = true } = {}) {
  if (problem.code !== 'wrong_code') return problem;
  const say = (text) => new ApiError(text, problem.status, problem.code);
  if (isRecovery) return say('Záložní kód nesouhlasí, nebo už byl použitý.');
  const clock = clockWords(problem.stored);
  return clock ? say(`Kód nesouhlasí, protože hodiny serveru jdou proti tomuhle zařízení ${clock}. Musí se srovnat.${hasRecovery ? ' Do té doby funguje jen záložní kód.' : ''}`) : problem;
}
