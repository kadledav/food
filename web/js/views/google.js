// The own Google account: adding it to the account of the app and taking it
// away. Where people log in only by Google there is nothing to change here.

import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { form } from '../form.js';
import { depart, linkWords } from '../google.js';
import { explained } from '../one-time.js';
import { proofOf } from '../proof.js';

export async function google({ session }) {
  const { user } = session();
  const [{ link }, step] = await Promise.all([api.google(), api.secondStep()]);
  const offer = session().google;
  const isOnly = offer === 'only';
  const box = h('div', { class: 'plain-page-part' });
  /** A form that proves who it is, for `work` with that proof. */
  const proving = (id, options, work) => {
    const proof = proofOf(user, id, { needsCode: step.state === 'on', label: 'Heslo', hint: 'To do Jídelníčku, ne ke Googlu.' });
    return form({ ...options, onsubmit: async () => {
      try {
        await work(proof.given());
      } catch (problem) {
        throw explained(problem);
      }
    } }, proof.fields);
  };

  const drawNone = () => fill(box, h('section', { class: 'panel' }, h('p', {}, 'Přihlášení přes Google tu není zapnuté.')));
  const drawFree = (invited) => fill(box,
    h('section', { class: 'panel' },
      h('p', {}, h('strong', {}, 'Nepřipojený.'), ' S\u00a0ním se přihlásíš jedním klepnutím, heslo bude fungovat dál.'),
      invited && h('p', {}, `Správce ti připsal ${invited.email}. Připojí se, až se jím poprvé přihlásíš.`),
      h('p', { class: 'hint' }, 'Kdo se dostane do tvého Googlu, dostane se pak i\u00a0sem. Měj ho proto dobře zabezpečený.'),
      proving('google-link', { button: 'Připojit Google', busy: 'Otevírám Google…' }, (proof) => depart(() => api.linkGoogle(proof)))));
  let unknown = 'Neznáš ho? Odpoj ho a\u00a0změň si heslo.';
  if (isOnly) unknown = user.role === 'admin' ? 'Neznáš ho? Vyměnit ho jde jen na serveru příkazem food google.' : 'Neznáš ho? Řekni to správci, ať ti v\u00a0Účtech připíše tvůj.';
  const drawLinked = (linked) => fill(box,
    h('section', { class: 'panel' },
      h('p', {}, h('strong', {}, 'Připojený.'), ` ${linkWords(linked)}`),
      !offer && h('p', {}, 'Přihlášení přes Google tu teď nefunguje. Až zase bude, účet jím půjde otevřít.'),
      h('p', {}, unknown),
      h('p', { class: 'hint' }, 'Při přihlášení přes Google se aplikace neptá na heslo ani na svůj druhý krok, to hlídá Google.')),
    !isOnly && h('section', { class: 'panel' },
      h('details', {}, h('summary', {}, 'Odpojit Google'),
        h('p', { class: 'hint' }, 'Pak se přihlásíš jen heslem. Ostatní zařízení se odhlásí a\u00a0klíče pro Zkratky v\u00a0iPhonu i\u00a0ke čtení se zruší.'),
        proving('google-unlink', { button: 'Odpojit', quiet: true }, async (proof) => {
          await api.unlinkGoogle(proof);
          notice('Google je odpojený.');
          if (offer) drawFree(null);
          else drawNone();
        }))));

  if (link?.used) drawLinked(link);
  else if (!offer) drawNone();
  else drawFree(link);
  return h('section', { class: 'plain-page second-step' },
    h('h1', {}, 'Přihlášení přes Google'),
    box,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
