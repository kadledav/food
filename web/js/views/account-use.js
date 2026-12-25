// One account for an administrator: how much it is used, what it costs, how
// much it may ask and which model answers. Only numbers.

import * as api from '../api.js';
import { h, notice } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { plural } from '../format.js';
import { modelsPart } from '../models.js';
import { Changed, pick, saveOver } from '../saved.js';
import { pastPart, priceHint } from '../spending.js';

const GONE = 'Tenhle účet už neexistuje.';

/** `check` asks the server again who is logged in and what they may. */
export async function accountUse({ id, session, check }) {
  if (session().user.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  const [all, past, models] = await Promise.all([api.accounts(), api.activityOf(id), api.modelsOf(id)]);
  let account = pick(all, id, GONE);
  const { default_limit: usual, most_limit: most } = past;

  /** Saves over the account as it was shown; `save` gets its revision. */
  const change = async (sent, save, text, load = async () => pick(await api.accounts(), id, GONE)) => {
    try {
      account = await saveOver({
        revision: account.revision,
        sent,
        save: () => save(account.revision),
        load,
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
        value === 0 ? 'Rozbory jsou vypnuté.' : `Limit je ${plural(value ?? usual, 'rozbor', 'rozbory', 'rozborů')} na den.`);
    } }, field('Rozborů za den', limit, `Prázdné znamená výchozích ${usual}. S\u00a0nulou účet AI nepoužívá a\u00a0zapisuje ručně, kódem, hledáním nebo z\u00a0vlastních jídel. Platí hned.`));
  };

  const modelsForm = () => {
    const part = modelsPart(models);
    const lost = models.lost && h('p', {}, 'Model, který měl účet nastavený, už aplikace nenabízí. Než vybereš znovu, platí „Levný“.');
    return form({ button: 'Uložit rozbory', quiet: true, onsubmit: async () => {
      const setting = part.read();
      await change({ setting }, (revision) => api.chooseModels(id, revision, setting), 'Uloženo, platí od dalšího rozboru.', async () => {
        const [accounts, now] = await Promise.all([api.accounts(), api.modelsOf(id)]);
        return { ...pick(accounts, id, GONE), setting: now.setting };
      });
      if (lost) lost.remove();
    } }, lost, part.element);
  };

  return h('section', { class: 'settings' },
    h('h1', {}, account.name),
    h('section', {}, h('h2', {}, 'Limit'), limitForm()),
    // Without a key to the API the presets stand on nothing.
    models.usual && h('section', {}, h('h2', {}, 'Rozbory přes AI'), modelsForm()),
    h('section', {}, h('h2', {}, 'Používání'), pastPart(past), priceHint(past.since)),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/ucty' }, 'Zpět')));
}
