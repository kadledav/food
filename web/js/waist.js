// Writing down the waist. Nobody has to, so nothing in the app asks for it.

import { askNumber } from './asking.js';
import { askChanged, dated } from './dated.js';
import { amount } from './form.js';
import { centimetres } from './format.js';

/** What `dated` returns, about waists: `cm` of each is null for a deletion. */
export const { unsent: unsentWaists, drop: dropWaist, againWords, resend: resendWaist, store: storeWaist } = dated({
  kind: 'waist', unit: 'cm', memory: 'measured', invalid: 'Pas zadej v centimetrech, třeba 82,5.',
  questions: {
    unusual_waist: (cm) => ({ ask: `Opravdu ${centimetres(cm)}?`, yes: 'Ano, uložit', no: 'Opravit', agreed: { sure: true } }),
    waist_changed: askChanged(centimetres, 'ho'),
  },
});

/** Resolves to true when something changed. `stored` {date, cm} is one to correct; the server does not have it when `isRefused`. */
export const askWaist = (stored = null, isRefused = false) => askNumber({
  stored,
  input: amount('waist', stored?.cm, { unit: 'cm', required: true, autofocus: true, placeholder: 'třeba 82,5' }),
  words: {
    add: 'Zapsat pas', change: 'Opravit pas', label: 'Pas (cm)', stored: 'Pas je zapsaný.', waiting: 'Pas čeká v telefonu, odešle se sám.',
    deleted: 'Pas je smazaný.', going: 'Pas se smaže, až bude signál.',
    hint: 'Metr patří doprostřed mezi spodní žebro a\u00a0kyčel, po výdechu. Úplně stačí jednou za měsíc.',
  },
  store: (date, cm) => storeWaist(date, cm, { known: isRefused ? null : stored?.cm ?? null }),
});
