// Writing down the weight, from any screen.

import * as api from './api.js';
import { confirmed, h, notice, sheet } from './dom.js';
import { amount, field, form, numberOf } from './form.js';
import { kilograms, now, number } from './format.js';
import { loadPerson, person } from './person.js';

/** Stores it; an unusual one only when the person confirms it. False when not. */
export async function storeWeight(date, kg) {
  if (!Number.isFinite(kg)) throw new api.ApiError('Váhu zadej v kilogramech, třeba 65,4.', 422);
  try {
    await api.saveWeight(date, kg);
  } catch (problem) {
    if (problem.code !== 'unusual_weight') throw problem;
    if (!await confirmed(`Opravdu ${kilograms(kg)}?`, problem.message, 'Ano, uložit', 'Opravit')) return false;
    await api.saveWeight(date, kg, true);
  }
  return true;
}

/** Resolves to true when something changed. `stored` {date, kg} is one to correct. */
export async function askWeight(stored = null) {
  let changed = false;
  const last = person()?.weight_kg;
  const kg = amount('weight', stored?.kg, { required: true, autofocus: true, placeholder: last ? `naposledy ${number(last)}` : 'třeba 65,4' });
  const date = h('input', { type: 'date', id: 'weight-date', value: stored?.date ?? now().date, max: now().date, min: '2000-01-01', required: true, disabled: stored !== null });
  const finish = async (close, text) => {
    changed = true;
    close();
    notice(text);
    // The target follows from the weight. Without an answer the old one stays till the next time.
    await loadPerson().catch((problem) => { if (!(problem instanceof api.ApiError) || !problem.passing) throw problem; });
  };
  await sheet(stored ? 'Opravit váhu' : 'Zapsat váhu', (close) => [
    form({ button: 'Uložit', onsubmit: async () => { if (await storeWeight(date.value, numberOf(kg.value))) await finish(close, 'Váha je zapsaná.'); } },
      h('div', { class: 'pair' }, field('Váha (kg)', kg), field('Den', date))),
    stored && h('button', { type: 'button', class: 'danger', onclick: async () => { await api.removeWeight(stored.date); await finish(close, 'Váha je smazaná.'); } }, 'Smazat'),
    h('button', { type: 'button', onclick: close }, 'Zavřít'),
  ].filter(Boolean));
  return changed;
}
