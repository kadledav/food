// Writing down the weight, from any screen.

import * as api from './api.js';
import { confirmed, h, notice, sheet } from './dom.js';
import { amount, field, form, numberOf } from './form.js';
import { kilograms, now, number } from './format.js';
import { loadPerson, person } from './person.js';
import { discard, queue, send, tryAgain, unsent } from './queue.js';

const unlessPassing = (problem) => { if (!(problem instanceof api.ApiError) || !problem.passing) throw problem; };

/** Weighings that wait in this phone: {key, date, kg, state, problem, code} of each. */
export const unsentWeights = () => unsent('weight');
export const dropWeight = (key) => discard(key);
/** `sure`: it is right although it is unusual. */
export const resendWeight = (key, sure) => tryAgain(key, sure ? { sure } : {});

// The target follows from the weight. Without an answer the old one stays till the next time.
queue.addEventListener('sent', ({ detail: { job } }) => { if (job.kind === 'weight') loadPerson().catch(unlessPassing); });

/** The last one of a day stays, so an older one must not come after it. */
async function dropWaiting(date) {
  for (const job of unsentWeights()) if (job.date === date) await dropWeight(job.key);
}

/**
 * Stores it; an unusual one only when the person confirms it. Without a signal
 * it waits in the phone. Resolves to `stored`, `waiting` or `refused`.
 */
export async function storeWeight(date, kg) {
  if (!Number.isFinite(kg)) throw new api.ApiError('Váhu zadej v kilogramech, třeba 65,4.', 422);
  await dropWaiting(date);
  try {
    await api.saveWeight(date, kg);
  } catch (problem) {
    if (problem.passing) {
      await send({ kind: 'weight', date, kg, sure: false });
      return 'waiting';
    }
    if (problem.code !== 'unusual_weight') throw problem;
    if (!await confirmed(`Opravdu ${kilograms(kg)}?`, problem.message, 'Ano, uložit', 'Opravit')) return 'refused';
    await api.saveWeight(date, kg, true);
  }
  return 'stored';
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
    await loadPerson().catch(unlessPassing);
  };
  await sheet(stored ? 'Opravit váhu' : 'Zapsat váhu', (close) => [
    form({ button: 'Uložit', onsubmit: async () => {
      const outcome = await storeWeight(date.value, numberOf(kg.value));
      if (outcome !== 'refused') await finish(close, outcome === 'stored' ? 'Váha je zapsaná.' : 'Váha čeká v telefonu, odešle se sama.');
    } },
      h('div', { class: 'pair' }, field('Váha (kg)', kg), field('Den', date))),
    stored && h('button', { type: 'button', class: 'danger', onclick: async () => { await dropWaiting(stored.date); await api.removeWeight(stored.date); await finish(close, 'Váha je smazaná.'); } }, 'Smazat'),
    h('button', { type: 'button', onclick: close }, 'Zavřít'),
  ].filter(Boolean));
  return changed;
}
