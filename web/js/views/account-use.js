// One account for an administrator: how much it is used, what it costs and how
// much it may ask. Only numbers.

import * as api from '../api.js';
import { h, notice } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { Changed, pick, saveOver } from '../saved.js';
import { pastPart, priceHint } from '../spending.js';

const GONE = 'Tenhle účet už neexistuje.';

/** `check` asks the server again who is logged in and what they may. */
export async function accountUse({ id, session, check }) {
  if (session().user.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  const [all, past] = await Promise.all([api.accounts(), api.activityOf(id)]);
  let account = pick(all, id, GONE);
  const { default_limit: usual, most_limit: most } = past;

  /** Saves over the account as it was shown; `save` gets its revision. */
  const change = async (sent, save, text) => {
    try {
      account = await saveOver({
        revision: account.revision,
        sent,
        save: () => save(account.revision),
        load: async () => pick(await api.accounts(), id, GONE),
      });
    } catch (problem) {
      if (problem instanceof Changed) account = problem.stored;
      throw problem;
    }
    notice(text);
    // The own buttons for photos follow it.
    if (id === session().user.id) await check();
  };

  const limitForm = () => {
    const limit = amount('daily-limit', account.daily_analyses ?? NaN, { maxlength: 3, inputmode: 'numeric', placeholder: String(usual) });
    return form({ button: 'Uložit limit', quiet: true, onsubmit: async () => {
      const value = limit.value.trim() === '' ? null : numberOf(limit);
      if (value !== null && !(Number.isInteger(value) && value >= 0 && value <= most)) throw new api.ApiError(`Zadej celé číslo 0 až ${most}, nebo pole nech prázdné.`, 422);
      await change({ daily_analyses: value }, (revision) => api.limitAnalyses(id, revision, value),
        value === 0 ? 'Rozbory jsou vypnuté.' : `Limit je ${value ?? usual} rozborů na den.`);
    } }, field('Rozborů za den', limit, `Prázdné znamená výchozích ${usual}. S\u00a0nulou účet AI nepoužívá a\u00a0zapisuje ručně, kódem nebo z\u00a0vlastních jídel. Platí hned.`));
  };

  return h('section', { class: 'settings' },
    h('h1', {}, account.name),
    h('section', {}, h('h2', {}, 'Limit'), limitForm()),
    h('section', {}, h('h2', {}, 'Používání'), pastPart(past), priceHint(past.since)),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/ucty' }, 'Zpět')));
}
