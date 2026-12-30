// Keys with which a program reads the diary of the person: what one opens, for
// how long, and who makes it. Unlike a key of a shortcut it gives the meals
// away, so making it wants a proof and it always ends.

import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { choice } from '../form.js';
import { fullDay, momentOf } from '../format.js';
import { googleProof, proveForm } from '../google.js';
import { explained } from '../one-time.js';
import { proofOf } from '../proof.js';
import { ownKeys, usedWords } from './own-keys.js';

/** The server knows how long at most. */
const DAYS = [[7, '7\u00a0dní'], [30, '30\u00a0dní'], [90, '90\u00a0dní']];
const USUAL_DAYS = 30;

const dayOf = (seconds) => fullDay(momentOf(seconds * 1000).date);
const describe = (key) => (key.ends * 1000 <= Date.now()
  ? `Skončil ${dayOf(key.ends)}, už nic nepřečte`
  : `Platí do ${dayOf(key.ends)}. ${usedWords(key)}`);

/** `guard` takes what to ask before this screen is left, null for nothing. */
export async function reading({ session, signal, guard }) {
  const { user, google } = session();
  /** Where there are no passwords, Google proves who it is; null where they are. */
  const byGoogle = google === 'only' ? googleProof((await api.google()).proved) : null;
  let hasStep = (await api.secondStep()).state === 'on';

  /** Shows the field for a code as soon as it is known that it is needed. */
  let askForCode = () => {};
  const more = () => {
    if (byGoogle && !byGoogle.holds()) return { instead: proveForm() };
    const days = choice('days', 'Jak dlouho má platit', DAYS, USUAL_DAYS);
    const password = byGoogle ? null : proofOf(user, 'reading', { needsCode: false, label: 'Heslo', hint: 'Aby klíč nevytvořil někdo, komu se dostane do ruky tvůj telefon.' });
    const code = proofOf(user, 'reading', { needsCode: true, hasPassword: false });
    const codeAsks = h('div', { class: 'more-fields' });
    askForCode = () => fill(codeAsks, hasStep && code.fields);
    askForCode();
    return {
      fields: [days.element, ...(password?.fields ?? []), codeAsks],
      given: () => ({ days: Number(days.read()), proof: { ...password?.given(), ...(hasStep && code.given()) } }),
    };
  };
  const refused = (problem) => {
    if (byGoogle && problem.code === 'proof_needed') {
      byGoogle.end();
      notice('Potvrzení přes Google už vypršelo. Potvrď to znovu.');
      return null;
    }
    if (problem.code !== 'code_needed') return explained(problem);
    // It was turned on elsewhere.
    hasStep = true;
    askForCode();
    return new api.ApiError('Doplň ještě kód druhého kroku.', problem.status, problem.code);
  };

  const keys = await ownKeys({
    signal,
    guard,
    calls: { all: api.readingKeys, add: api.addReadingKey, remove: api.removeReadingKey },
    name: 'Počítač',
    words: {
      place: 'Podle programu nebo počítače, ve kterém bude.',
      secret: 'Kdo ho má, přečte tvoje jídla i\u00a0fotky. Neposílej ho v\u00a0chatu ani e-mailem.',
      revoking: 'Program s\u00a0ním hned přestane číst. Co už má stažené, to mu zůstane.',
    },
    describe,
    more,
    refused,
  });
  return h('section', { class: 'plain-page key-page' },
    h('h1', {}, 'Přístup ke čtení'),
    h('p', {}, 'Klíč pro program na tvém počítači, který si má přečíst tvůj jídelníček. Nemusíš mu dávat heslo.'),
    h('section', {},
      h('h2', {}, 'Co s\u00a0ním jde přečíst'),
      h('ul', { class: 'points' },
        h('li', {}, 'Všechna zapsaná jídla: kdy, složení a\u00a0hodnoty.'),
        h('li', {}, 'Fotky jídel a\u00a0poznámky k\u00a0nim.'),
        h('li', {}, 'Co odhadla AI, na co se ptala, a\u00a0tvoje odpovědi a\u00a0opravy větou.')),
      h('p', {}, 'Váhu, pas, potíže ani profil nepřečte, ani nic z\u00a0jiných účtů. Nic nezapíše a\u00a0nesmaže. Co o\u00a0zdraví napíšeš do poznámky k\u00a0jídlu, to ale přečte.'),
      h('p', {}, h('strong', {}, 'Kdo klíč má, přečte to všechno taky.'), ' Dej ho jen programu, kterému věříš, a\u00a0až ho nebudeš potřebovat, zruš ho.')),
    h('section', {}, h('h2', {}, 'Klíč'), keys),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
