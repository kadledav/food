// Keys for shortcuts of an iPhone, and how to make the shortcuts. The secret of
// a new key is nowhere but on this screen: not in the storage of the phone, in
// an address or in a log.

import * as api from '../api.js';
import { copyText } from '../clipboard.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { momentOf, named, now, said } from '../format.js';
import { shortcutGuide } from './shortcut-guide.js';

const when = (seconds) => said(momentOf(seconds * 1000), now().date);
const usedWords = ({ created, used }) => (used === null ? `Nepoužitý, vytvořený ${when(created)}` : `Naposledy použitý ${when(used)}`);

/** "Telefon", or the first "Telefon 2" that is free. */
function freeName(keys) {
  const taken = new Set(keys.map(({ name }) => name));
  for (let number = 1; ; number += 1) {
    const name = number === 1 ? 'Telefon' : `Telefon ${number}`;
    if (!taken.has(name)) return name;
  }
}

/** `guard` takes what to ask before this screen is left, null for nothing. */
export async function shortcuts({ session, signal, guard }) {
  let keys = await api.shortcutKeys();
  const list = h('ul', { class: 'shortcut-keys' });
  const fresh = h('div', {});
  const making = h('div', {});

  /** Reads the list again. */
  const load = async () => {
    const next = await api.shortcutKeys();
    if (JSON.stringify(next) === JSON.stringify(keys)) return;
    keys = next;
    drawList();
  };

  /** For what the person did not ask for: without it the list only stays as it was. */
  const quietly = async (work) => {
    try {
      await work;
    } catch (problem) {
      // Who is logged in is asked elsewhere.
      if (!(problem instanceof api.ApiError)) throw problem;
    }
  };

  // ── the new key ─────────────────────────────────────────────────────────

  /** The id of the key whose secret is on the screen. */
  let shown = null;
  const hide = () => {
    shown = null;
    guard(null);
    fill(fresh);
  };
  const show = ({ id, name, secret }) => {
    let isCopied = false;
    const code = h('code', { class: 'secret', oncopy: () => { isCopied = true; } }, secret);
    const copy = async () => {
      const isDone = await copyText(code);
      isCopied ||= isDone;
      notice(isDone ? 'Klíč je zkopírovaný.' : 'Zkopírovat to nejde. Podrž na klíči prst a zvol Kopírovat.');
    };
    const mayGo = async () => isCopied
      || confirmed('Odejít bez klíče?', 'Klíč ještě nemáš zkopírovaný a podruhé ho neuvidíš.', 'Odejít', 'Zůstat');
    shown = id;
    guard(mayGo);
    const panel = h('section', { class: 'new-key', tabindex: -1 },
      h('h3', {}, `Klíč ${named(name)} je hotový`),
      h('p', {}, 'Zkopíruj si ho hned, podruhé už ho neuvidíš.'),
      code,
      h('div', { class: 'actions' },
        h('button', { type: 'button', class: 'primary', onclick: copy }, 'Zkopírovat klíč'),
        h('button', { type: 'button', onclick: async () => { if (await mayGo()) hide(); } }, 'Skrýt')),
      h('p', { class: 'hint' }, 'Nikomu ho neposílej. Ani hotovou zkratku, klíč je uvnitř.'));
    fill(fresh, panel);
    panel.focus();
  };

  /**
   * The last try, {name, known}: its answer may have got lost, or the browser
   * may have sent it twice. Nobody has ever seen a key made so.
   */
  let tried = null;
  /** Revokes such keys and reads the list. `known` are the ids from just before the try. */
  const sweep = async ({ name, known }) => {
    for (const key of await api.shortcutKeys()) {
      if (!known.has(key.id) && key.name === name && key.used === null) await api.removeShortcutKey(key.id);
    }
    tried = null;
    await load();
  };
  const make = async (name) => {
    if (tried) await sweep(tried);
    const known = new Set((await api.shortcutKeys()).map(({ id }) => id));
    tried = { name, known };
    try {
      const made = await api.addShortcutKey(name);
      known.add(made.id);
      return made;
    } catch (problem) {
      if (!problem.unreachable) tried = null;
      throw problem;
    }
  };
  const newKey = () => {
    const name = h('input', { id: 'key-name', required: true, maxlength: 40, autocomplete: 'off', value: freeName(keys) });
    return form({ button: 'Vytvořit klíč', quiet: keys.length > 0, onsubmit: async () => {
      const { secret, ...key } = await make(name.value.trim().replace(/\s+/g, ' '));
      if (signal.aborted) return;
      // What cannot be shown again needs no other answer first.
      show({ ...key, secret });
      keys = [...keys, key];
      drawList();
      drawMaking();
      await quietly(sweep(tried));
    } }, field('Název klíče', name, 'Podle zařízení, ve kterém bude.'));
  };

  // ── those that are there ────────────────────────────────────────────────

  const revoke = async ({ id, name }) => {
    if (!await confirmed(`Zrušit klíč ${named(name)}?`, 'Zkratky s\u00a0ním hned přestanou fungovat. Zapsaná jídla zůstanou.', 'Zrušit klíč', 'Nechat')) return;
    try {
      await api.removeShortcutKey(id);
    } catch (problem) {
      // Somebody was faster, or the first answer got lost.
      if (problem.status !== 404) throw problem;
    }
    if (signal.aborted) return;
    if (shown === id) hide();
    keys = keys.filter((key) => key.id !== id);
    drawList();
    drawMaking();
    notice(`Klíč ${named(name)} je zrušený.`);
  };
  const row = (key) => h('li', {},
    h('p', {}, h('strong', {}, key.name), h('small', {}, usedWords(key))),
    h('button', { type: 'button', 'aria-label': `Zrušit klíč ${named(key.name)}`, 'data-focus': `key-${key.id}`, onclick: () => revoke(key) }, 'Zrušit'));
  function drawList() {
    fill(list, keys.map(row));
    list.hidden = keys.length === 0;
  }
  /** Not with the list: a name that is being typed stays. */
  function drawMaking() {
    fill(making, keys.length === 0 ? newKey() : h('details', {}, h('summary', {}, 'Další klíč'), newKey()));
  }
  drawList();
  drawMaking();

  // The person comes back from the app Shortcuts: was the key used there?
  document.addEventListener('visibilitychange', () => { if (!document.hidden) quietly(load()); }, { signal });

  return h('section', { class: 'plain-page shortcuts' },
    h('h1', {}, 'Rychlý zápis z\u00a0iPhonu'),
    h('p', {}, 'Zkratka v\u00a0iPhonu zapíše jídlo, aniž otevřeš aplikaci: vyfotíš ho a za chvíli přijde oznámení, kolik má tuku.'),
    h('section', {},
      h('h2', {}, 'Klíč'),
      h('p', {}, 'Zkratka ho má místo hesla. Umí s\u00a0ním zapsat jídlo nebo váhu, zeptat se a\u00a0říct dnešní součet. Jednotlivá jídla s\u00a0ním nikdo nepřečte.'),
      fresh, list, making),
    h('section', {}, h('h2', {}, 'Návod'), shortcutGuide({ hasPasswords: session().google !== 'only' })),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
