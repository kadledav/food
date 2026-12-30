// Keys that a person makes for what cannot log in: a list of them, a form for a
// new one and its secret, which is nowhere but on this screen: not in the
// storage of the phone, in an address or in a log.

import { ApiError } from '../api.js';
import { copyText } from '../clipboard.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { momentOf, named, now, said } from '../format.js';
import { newKey } from '../key.js';

const when = (seconds) => said(momentOf(seconds * 1000), now().date);
export const usedWords = ({ created, used }) => (used === null ? `Nepoužitý, vytvořený ${when(created)}` : `Naposledy použitý ${when(used)}`);

/** "Telefon", or the first "Telefon 2" that is free. */
function freeName(base, keys) {
  const taken = new Set(keys.map(({ name }) => name));
  for (let number = 1; ; number += 1) {
    const name = number === 1 ? base : `${base} ${number}`;
    if (!taken.has(name)) return name;
  }
}

/** What a new key needs besides its name, when it is nothing. */
const NOTHING_MORE = () => ({ fields: [], given: () => ({}) });

/**
 * `guard` takes what to ask before the screen is left, null for nothing.
 *
 *   calls     {all, add, remove} of the API; `add` takes {name, attempt} and what `given` says
 *   name      how the first key is called
 *   words     {place, secret, revoking}: whom a name is to say, a warning under
 *             the secret, and what happens when a key is revoked
 *   describe  what to say about a key in the list
 *   more      makes what else a new key needs: {fields, given}, or {instead},
 *             what to show for the form. Asked for every new form.
 *   refused   gets a refusal; the error to show, or null when the form is to be made again
 *
 * Returns the elements to show.
 */
export async function ownKeys({
  signal, guard, calls, name: base, words, describe = usedWords, more = NOTHING_MORE, refused = (problem) => problem,
}) {
  let keys = await calls.all();
  const list = h('ul', { class: 'own-keys' });
  const fresh = h('div', {});
  const making = h('div', {});

  /** Reads the list again. */
  const load = async () => {
    const next = await calls.all();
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
      if (!(problem instanceof ApiError)) throw problem;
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
      h('p', { class: 'hint' }, words.secret));
    fill(fresh, panel);
    panel.focus();
  };

  /**
   * The last try, {attempt, made}: its answer may have got lost, or the browser
   * may have sent it twice. Nobody has ever seen a key made so, but for `made`.
   */
  let tried = null;
  /** Revokes such keys, only those of this very try, and reads the list. */
  const sweep = async ({ attempt, made }) => {
    for (const key of await calls.all()) {
      if (key.attempt === attempt && key.id !== made) await calls.remove(key.id);
    }
    tried = null;
    await load();
  };
  const make = async (name, given) => {
    if (tried) await sweep(tried);
    tried = { attempt: newKey(), made: null };
    try {
      const made = await calls.add({ ...given, name, attempt: tried.attempt });
      tried.made = made.id;
      return made;
    } catch (problem) {
      // A code that was used already may be of the first of two such requests.
      if (!problem.unreachable && problem.code !== 'wrong_code') tried = null;
      throw problem;
    }
  };
  const newForm = () => {
    const { instead = null, fields, given } = more();
    if (instead) return instead;
    const name = h('input', { id: 'key-name', required: true, maxlength: 40, autocomplete: 'off', value: freeName(base, keys) });
    return form({ button: 'Vytvořit klíč', quiet: keys.length > 0, onsubmit: async () => {
      let made;
      try {
        made = await make(name.value.trim().replace(/\s+/g, ' '), given());
      } catch (problem) {
        const error = problem instanceof ApiError ? refused(problem) : problem;
        if (error) throw error;
        drawMaking(true);
        return;
      }
      const { secret, ...key } = made;
      if (signal.aborted) return;
      // What cannot be shown again needs no other answer first.
      show({ ...key, secret });
      keys = [...keys, key];
      drawList();
      drawMaking();
      await quietly(sweep(tried));
    } }, field('Název klíče', name, words.place), ...fields);
  };

  // ── those that are there ────────────────────────────────────────────────

  const revoke = async ({ id, name }) => {
    if (!await confirmed(`Zrušit klíč ${named(name)}?`, words.revoking, 'Zrušit klíč', 'Nechat')) return;
    try {
      await calls.remove(id);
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
    h('p', {}, h('strong', {}, key.name), h('small', {}, describe(key))),
    h('button', { type: 'button', 'aria-label': `Zrušit klíč ${named(key.name)}`, 'data-focus': `key-${key.id}`, onclick: () => revoke(key) }, 'Zrušit'));
  function drawList() {
    fill(list, keys.map(row));
    list.hidden = keys.length === 0;
  }
  /** Not with the list: a name that is being typed stays. */
  function drawMaking(open = false) {
    fill(making, keys.length === 0 ? newForm() : h('details', { open }, h('summary', {}, 'Další klíč'), newForm()));
  }
  drawList();
  drawMaking();

  // The person comes back from the other app: was the key used there?
  document.addEventListener('visibilitychange', () => { if (!document.hidden) quietly(load()); }, { signal });
  return [fresh, list, making];
}
