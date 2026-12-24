// Writing down the weight, from any screen.

import * as api from './api.js';
import { askNumber } from './asking.js';
import { askChanged, dated } from './dated.js';
import { amount } from './form.js';
import { kilograms, number } from './format.js';
import { loadPerson, person } from './person.js';
import { queue } from './queue.js';

const unlessPassing = (problem) => { if (!(problem instanceof api.ApiError) || !problem.passing) throw problem; };

const way = dated({
  kind: 'weight', unit: 'kg', memory: 'weighed', invalid: 'Váhu zadej v kilogramech, třeba 65,4.',
  questions: {
    unusual_weight: (kg) => ({ ask: `Opravdu ${kilograms(kg)}?`, yes: 'Ano, uložit', no: 'Opravit', agreed: { sure: true } }),
    weight_changed: askChanged(kilograms, 'ji'),
  },
});
/** What `dated` returns, about weights: `kg` of each is null for a deletion. */
export const { unsent: unsentWeights, doubtful: doubtfulWeights, drop: dropWeight, againWords, resend: resendWeight, store: storeWeight } = way;

// The target follows from the weight. Without an answer the old one stays till the next time.
queue.addEventListener('sent', ({ detail: { job } }) => { if (job.kind === 'weight') loadPerson().catch(unlessPassing); });

/** Resolves to true when something changed. `stored` {date, kg} is one to correct; the server does not have it when `isRefused`. */
export function askWeight(stored = null, isRefused = false) {
  const last = person()?.weight_kg ?? null;
  return askNumber({
    stored,
    input: amount('weight', stored?.kg, { unit: 'kg', required: true, autofocus: true, placeholder: last ? `naposledy ${number(last)}` : 'třeba 65,4' }),
    words: {
      add: 'Zapsat váhu', change: 'Opravit váhu', label: 'Váha (kg)', stored: 'Váha je zapsaná.', waiting: 'Váha čeká v telefonu, odešle se sama.',
      deleted: 'Váha je smazaná.', going: 'Váha se smaže, až bude signál.',
    },
    store: (date, kg) => storeWeight(date, kg, { known: isRefused ? null : stored?.kg ?? null, seen: last === null ? [] : [last] }),
  });
}
