// One account for an administrator: how much it is used, what it costs, how
// much it may ask and which model answers. Only numbers.

import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { plural } from '../format.js';
import { modelsPart } from '../models.js';
import { Changed, pick, saveOver } from '../saved.js';
import { pastPart, priceHint } from '../spending.js';

const GONE = 'Tenhle účet už neexistuje.';

/** `check` asks the server again who is logged in and what they may, `guard` takes what to ask before this screen is left. */
export async function accountUse({ id, session, check, guard }) {
  if (session().user.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  /** The account with what is set for it. */
  const load = async () => {
    const [all, models] = await Promise.all([api.accounts(), api.modelsOf(id)]);
    const account = pick(all, id, GONE);
    // A colleague may have saved between the two answers. Over the older one
    // of them nothing is saved unseen.
    const older = Math.min(account.revision, models.revision);
    return { ...account, revision: older, setting: models.setting, lost: models.lost, models };
  };
  const [first, past] = await Promise.all([load(), api.activityOf(id)]);
  const { default_limit: usual, most_limit: most } = past;
  let { revision } = first;
  const parts = [];

  /**
   * Saves what the form `part` has over the account as it was shown; `save`
   * gets its revision. Another administrator may have changed something
   * meanwhile: then the other form has to show that, not save over it.
   */
  const change = async (part, sent, save, text) => {
    const written = part.written();
    const follow = (stored) => {
      revision = stored.revision;
      for (const one of parts) if (one !== part) one.follow(stored);
    };
    try {
      const stored = await saveOver({
        revision,
        sent,
        save: () => save(revision),
        load: async () => {
          const found = await load();
          follow(found);
          return found;
        },
      });
      revision = stored.revision;
    } catch (problem) {
      // It has what the person wrote, and not what is stored.
      if (problem instanceof Changed) {
        part.shown = null;
        part.saved = null;
      }
      throw problem;
    }
    part.shown = JSON.stringify(sent);
    part.saved = written;
    notice(text);
    // The own buttons for photos follow it.
    if (id === session().user.id) await check();
  };

  /**
   * A form that is drawn anew when what it shows of the account, `of(account)`, is another.
   * `draw` gives also `written()`, what is in its fields now as a text.
   */
  const formPart = (of, draw) => {
    const element = h('div', {});
    const part = {
      element,
      shown: null,
      /** What `written()` gave when it was as the account is. */
      saved: null,
      follow: (account) => {
        const now = JSON.stringify(of(account));
        if (part.shown === now) return;
        part.shown = now;
        const drawn = draw(account, part);
        part.written = drawn.written;
        part.saved = part.written();
        fill(element, drawn.element);
      },
    };
    parts.push(part);
    part.follow(first);
    return element;
  };

  const limitForm = ({ daily_analyses: own }, part) => {
    const limit = amount('daily-limit', own ?? NaN, { maxlength: 3, inputmode: 'numeric', placeholder: String(usual) });
    const element = form({ button: 'Uložit limit', quiet: true, onsubmit: async () => {
      const value = limit.value.trim() === '' ? null : numberOf(limit);
      if (value !== null && !(Number.isInteger(value) && value >= 0 && value <= most)) throw new api.ApiError(`Zadej celé číslo 0 až ${most}, nebo pole nech prázdné.`, 422);
      await change(part, { daily_analyses: value }, (over) => api.limitAnalyses(id, over, value),
        value === 0 ? 'Rozbory jsou vypnuté.' : `Limit je ${plural(value ?? usual, 'rozbor', 'rozbory', 'rozborů')} na den.`);
    } }, field('Rozborů za den', limit, `Prázdné znamená výchozí limit ${usual}. S\u00a0nulou účet AI nepoužívá a\u00a0zapisuje ručně, kódem, hledáním nebo z\u00a0vlastních jídel. Platí hned.`));
    return { element, written: () => limit.value.trim() };
  };

  const modelsForm = ({ models }, part) => {
    const chosen = modelsPart(models);
    const lost = models.lost && h('p', {}, 'Model, který měl účet nastavený, už aplikace nenabízí. Než vybereš znovu, platí „Levný“.');
    const element = form({ button: 'Uložit rozbory', quiet: true, onsubmit: async () => {
      const setting = chosen.read();
      // A lost one reads as "Levný", but nobody saved that.
      await change(part, { setting, lost: false }, (over) => api.chooseModels(id, over, setting), 'Uloženo, platí od dalšího rozboru.');
      if (lost) lost.remove();
    } }, lost, chosen.element);
    return { element, written: () => JSON.stringify(chosen.read()) };
  };

  guard(async () => parts.every(({ saved, written }) => written() === saved)
    || confirmed('Odejít bez uložení?', 'Změny účtu ještě nejsou uložené.', 'Odejít', 'Zůstat'));
  return h('section', { class: 'settings' },
    h('h1', {}, first.name),
    h('section', {}, h('h2', {}, 'Limit'), formPart(({ daily_analyses: own }) => ({ daily_analyses: own }), limitForm)),
    // Without a key to the API the presets stand on nothing.
    first.models.usual && h('section', {}, h('h2', {}, 'Rozbory přes AI'), formPart(({ setting, lost }) => ({ setting, lost }), modelsForm)),
    h('section', {}, h('h2', {}, 'Používání'), pastPart(past), priceHint(past.since)),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/accounts' }, 'Zpět')));
}
