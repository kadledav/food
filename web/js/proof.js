// Who is at the phone? What cannot be taken back, or gives an account to
// somebody, wants a proof again: a phone left open must not be enough.

import { h } from './dom.js';
import { field } from './form.js';
import { recoveryInput } from './one-time.js';

/** So that a password manager knows whose password it is. */
export const whose = (user) => h('input', { type: 'text', autocomplete: 'username', value: user.name, hidden: true, readonly: true });

export const ownPassword = (id) => h('input', { type: 'password', id, autocomplete: 'current-password', required: true });

/**
 * Fields in which `user` proves it: the own password, and a code when
 * `needsCode`, so when the second step of logging in is on. `given()` is the
 * proof as the server wants it. Without `hasPassword` the person has just come
 * back from Google for that.
 */
export function proofOf(user, id, { needsCode, hasPassword = true, label = 'Tvoje heslo', hint = null }) {
  const password = hasPassword ? ownPassword(`${id}-password`) : null;
  const code = needsCode ? recoveryInput(`${id}-code`, 'one-time-code') : null;
  return {
    fields: [password && [whose(user), field(label, password, hint)], code && field('Kód', code, 'Z\u00a0aplikace, nebo záložní.')],
    given: () => ({ ...(password && { password: password.value }), ...(code && { code: code.value }) }),
  };
}
