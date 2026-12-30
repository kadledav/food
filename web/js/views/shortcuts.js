// Keys for shortcuts of an iPhone, and how to make the shortcuts.

import * as api from '../api.js';
import { h } from '../dom.js';
import { ownKeys } from './own-keys.js';
import { shortcutGuide } from './shortcut-guide.js';

/** `guard` takes what to ask before this screen is left, null for nothing. */
export async function shortcuts({ session, signal, guard }) {
  const keys = await ownKeys({
    signal,
    guard,
    calls: { all: api.shortcutKeys, add: api.addShortcutKey, remove: api.removeShortcutKey },
    name: 'Telefon',
    words: {
      place: 'Podle zařízení, ve kterém bude.',
      secret: 'Nikomu ho neposílej. Ani hotovou zkratku, klíč je uvnitř.',
      revoking: 'Zkratky s\u00a0ním hned přestanou fungovat. Zapsaná jídla zůstanou.',
    },
  });
  return h('section', { class: 'plain-page key-page shortcuts' },
    h('h1', {}, 'Rychlý zápis z\u00a0iPhonu'),
    h('p', {}, 'Zkratka v\u00a0iPhonu zapíše jídlo, aniž otevřeš aplikaci: vyfotíš ho a za chvíli přijde oznámení, kolik má tuku.'),
    h('section', {},
      h('h2', {}, 'Klíč'),
      h('p', {}, 'Zkratka ho má místo hesla. Umí s\u00a0ním zapsat jídlo nebo váhu, zeptat se a\u00a0říct dnešní součet. Jednotlivá jídla s\u00a0ním nikdo nepřečte.'),
      keys),
    h('section', {}, h('h2', {}, 'Návod'), shortcutGuide({ hasPasswords: session().google !== 'only' })),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
