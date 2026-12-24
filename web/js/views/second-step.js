// The second step of logging in: turning it on and off, and recovery codes. The
// secret and the codes are nowhere but on this screen: not in the storage of
// the phone, in an address of the app or in a log.

import * as api from '../api.js';
import { copyText } from '../clipboard.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { plural, sinceWords } from '../format.js';
import { googleProof, proveForm } from '../google.js';
import { ALL_LOST, ALL_LOST_BY_GOOGLE, digitsInput, explained, NOT_MINE, NOT_MINE_BY_GOOGLE } from '../one-time.js';
import { ownPassword, proofOf, whose } from '../proof.js';

/** So few recovery codes that it is time for new ones. */
const FEW = 2;

/**
 * What authenticator apps open: `otpauth:` of the Key URI format. The host as
 * the issuer lets the Passwords app of an iPhone offer the login it belongs to.
 */
function appLink(secret, name) {
  const host = location.hostname;
  return `otpauth://totp/${encodeURIComponent(host)}:${encodeURIComponent(name)}?secret=${secret}&issuer=${encodeURIComponent(host)}`;
}

/** `guard` takes what to ask before this screen is left, null for nothing. */
export async function secondStep({ session, signal, guard }) {
  const { user, google } = session();
  const isAdmin = user.role === 'admin';
  /** Where there are no passwords, Google proves who it is; null where they are. */
  const byGoogle = google === 'only' ? googleProof((await api.google()).proved) : null;
  const box = h('div', { class: 'plain-page-part' });
  const draw = (...content) => {
    if (!signal.aborted) fill(box, content);
  };
  const part = (...content) => h('section', { class: 'panel' }, content);

  /** Draws how it stands on the server. */
  const drawState = (stands) => {
    guard(null);
    if (stands.state === 'on') drawOn(stands);
    else if (stands.state === 'started') drawUnfinished();
    else drawOff();
  };
  const load = async () => drawState(await api.secondStep());
  /** The proof by Google has ended meanwhile: the screen offers it again. */
  const needsGoogle = (problem) => {
    if (!byGoogle || problem.code !== 'proof_needed') return false;
    byGoogle.end();
    load();
    notice('Potvrzení přes Google už vypršelo. Potvrď to znovu.');
    return true;
  };
  /**
   * Work of a form that was drawn for the state `from`. An answer may get lost,
   * and a browser may then send the request again by itself, which is refused:
   * only the state on the server says whether the first one has done it.
   */
  const settling = (from, work) => async () => {
    try {
      await work();
    } catch (problem) {
      if (needsGoogle(problem)) return;
      const isUnclear = problem.unreachable || problem instanceof api.Conflict || problem.code === 'wrong_code';
      const stands = isUnclear ? await api.secondStep().catch(() => from) : from;
      if (stands.state === from.state && stands.recovery_set === from.recovery_set) throw explained(problem, { hasRecovery: from.state === 'on' });
      drawState(stands);
      if (stands.state !== 'on' && problem instanceof api.Conflict) notice(problem.message);
    }
  };

  // ── off ─────────────────────────────────────────────────────────────────

  const startForm = (button) => {
    if (byGoogle && !byGoogle.holds()) return proveForm();
    if (byGoogle) return form({ button, onsubmit: async () => {
      try {
        drawStarted((await api.startSecondStep()).secret);
      } catch (problem) {
        if (!needsGoogle(problem)) throw problem;
      }
    } });
    const password = ownPassword('step-password');
    return form({ button, onsubmit: async () => {
      const { secret } = await api.startSecondStep(password.value);
      drawStarted(secret);
    } }, whose(user), field('Heslo', password, 'Pro jistotu ho zadej znovu.'));
  };
  const drawOff = () => (byGoogle ? drawOffByGoogle() : draw(
    part(
      h('p', {}, h('strong', {}, 'Vypnutý. '), 'K\u00a0přihlášení stačí jméno a\u00a0heslo.'),
      h('p', {}, 'Když ho zapneš, aplikace chce při přihlášení ještě kód, který ukazuje jen tvůj telefon. Samotné heslo pak cizímu člověku nestačí.'),
      h('p', { class: 'hint' }, 'Zařízení, na kterých už účet přihlášený je, se na kód ptát nebudou.')),
    part(startForm('Zapnout'))));
  const drawOffByGoogle = () => draw(
    part(
      h('p', {}, h('strong', {}, 'Vypnutý. '), isAdmin ? 'Na správu účtů stačí potvrzení přes Google.' : 'Přihlášení hlídá Google.'),
      isAdmin
        ? [
          h('p', {}, 'Když ho zapneš, chce aplikace ke správě účtů ještě kód, třeba z\u00a0Hesel. Ta ho bez Face\u00a0ID nebo kódu telefonu neukážou, takže odemčený telefon sám nestačí. Jako správci ti to doporučujeme.'),
          h('p', { class: 'hint' }, 'Při přihlášení přes Google se na kód neptá.'),
        ]
        : h('p', {}, 'Tobě teď k\u00a0ničemu nebude: při přihlášení přes Google se na kód aplikace neptá, chce ho jen od správců ke správě účtů. Zapni si radši dvoufázové ověření u\u00a0Googlu.')),
    part(startForm('Zapnout')));

  // ── the secret is given out ─────────────────────────────────────────────

  const confirmForm = () => {
    const code = digitsInput('step-code', () => element.requestSubmit());
    const element = form({ button: 'Dokončit zapnutí', onsubmit: settling({ state: 'started' }, async () => {
      try {
        drawRecovery('Druhý krok je zapnutý', await api.confirmSecondStep(code.value));
      } catch (problem) {
        if (problem.code === 'wrong_code') code.value = '';
        throw problem;
      }
    }) }, field('Kód z\u00a0aplikace', code, 'Šest číslic, které teď ukazuje. Mění se každých 30\u00a0sekund.'));
    return element;
  };
  const drawStarted = (secret) => {
    const text = h('code', { class: 'secret' }, secret);
    const copy = async () => {
      notice(await copyText(text) ? 'Klíč je zkopírovaný.' : 'Zkopírovat to nejde. Podrž na klíči prst a\u00a0zvol Kopírovat.');
    };
    draw(
      part(
        h('h2', {}, '1. Přidej klíč do aplikace'),
        h('p', {}, byGoogle ? 'Na iPhonu do Hesel. Když tam přihlášení do jídelníčku nemáš, založí se nové.' : 'Na iPhonu do Hesel, k\u00a0přihlášení do jídelníčku. Kódy ti pak nabídne sám nad klávesnicí.'),
        h('a', { class: 'button primary', href: appLink(secret, user.name) }, 'Otevřít Hesla'),
        h('details', {}, h('summary', {}, 'Přidat ho ručně'),
          h('p', { class: 'hint' }, 'Do jiné aplikace na kódy nebo na jiném zařízení. Nikomu ho neposílej.'),
          text,
          h('button', { type: 'button', onclick: copy }, 'Zkopírovat klíč'))),
      part(
        h('h2', {}, '2. Opiš z\u00a0ní kód'),
        confirmForm()));
  };
  /** The page was loaded again meanwhile, perhaps while the person was in the other app. */
  const drawUnfinished = () => draw(
    part(
      h('p', {}, h('strong', {}, 'Ještě není zapnutý. '), 'Zbývá opsat kód z\u00a0aplikace, do které je přidaný klíč.'),
      confirmForm()),
    part(
      h('h2', {}, 'Klíč v\u00a0aplikaci není?'),
      h('p', { class: 'hint' }, 'Podruhé se ukázat nedá, dostaneš nový.'),
      startForm('Začít znovu')));

  // ── recovery codes, shown once ──────────────────────────────────────────

  const drawRecovery = (title, { recovery, recovery_set: set }) => {
    let isCopied = false;
    let told = null;
    /** Tells the server. Without an answer it is tried again on leaving; at worst this screen asks for new codes. */
    const tell = () => {
      told ??= api.recoverySeen(set).catch(() => { told = null; });
      return told;
    };
    const copied = () => {
      isCopied = true;
      tell();
    };
    const list = h('pre', { class: 'secret recovery', tabindex: 0, oncopy: copied }, recovery.join('\n'));
    const copy = async () => {
      const isDone = await copyText(list);
      if (isDone) copied();
      notice(isDone ? 'Kódy jsou zkopírované.' : 'Zkopírovat to nejde. Podrž na nich prst a\u00a0zvol Kopírovat.');
    };
    const mayGo = async () => {
      if (!isCopied && !await confirmed('Máš kódy uložené?', `Podruhé je neuvidíš. Bez nich a\u00a0bez telefonu ${byGoogle ? 'druhý krok nevypneš' : 'se nepřihlásíš'}.`, 'Mám', 'Zpět ke kódům')) return false;
      tell();
      return true;
    };
    guard(mayGo);
    const heading = h('h2', { tabindex: -1 }, title);
    draw(part(
      heading,
      h('p', {}, `Tohle jsou záložní kódy, kdyby se telefon s\u00a0aplikací ztratil. Každý ${byGoogle ? 'jednou nahradí kód z\u00a0aplikace' : 'tě jednou přihlásí'}. Ulož si je jinam než do telefonu, nejlíp je opiš na papír. Podruhé je neuvidíš.`),
      list,
      h('div', { class: 'actions' },
        h('button', { type: 'button', class: 'primary', onclick: copy }, 'Zkopírovat kódy'),
        h('button', { type: 'button', onclick: async () => {
          if (!await mayGo()) return;
          await tell();
          await load();
        } }, 'Hotovo'))));
    heading.focus({ preventScroll: true });
    scrollTo({ top: 0, behavior: 'instant' });
  };

  // ── on ──────────────────────────────────────────────────────────────────

  const bothForm = (name, options, work) => {
    const proof = proofOf(user, name, { needsCode: true, hasPassword: !byGoogle, label: 'Heslo' });
    return form({ ...options, quiet: true, onsubmit: work(proof.given) }, proof.fields);
  };
  const drawOn = (stands) => {
    const left = stands.recovery_left;
    // Nobody said that they have them: the answer or the phone may have got lost.
    const isUnseen = !stands.recovery_seen;
    const renewing = h('details', { open: isUnseen || left <= FEW }, h('summary', {}, 'Nové záložní kódy'),
      h('p', { class: 'hint' }, 'Dosavadní přestanou platit.'),
      bothForm('renew', { button: 'Vytvořit nové kódy' }, (read) => settling(stands, async () => {
        drawRecovery('Nové záložní kódy', await api.renewRecoveryCodes(read()));
      })));
    const ending = h('details', {}, h('summary', {}, 'Vypnout druhý krok'),
      h('p', { class: 'hint' }, byGoogle ? 'Na správu účtů pak bude stačit potvrzení přes Google. Záložní kódy přestanou platit.' : 'K\u00a0přihlášení pak bude stačit heslo. Záložní kódy přestanou platit.'),
      bothForm('off', { button: 'Vypnout' }, (read) => settling(stands, async () => {
        await api.endSecondStep(read());
        drawOff();
        notice('Druhý krok je vypnutý. Klíč můžeš z\u00a0aplikace smazat.');
      })));
    const lost = [
      h('p', { class: 'hint' }, byGoogle ? ALL_LOST_BY_GOOGLE : ALL_LOST),
      h('p', { class: 'hint' }, byGoogle ? NOT_MINE_BY_GOOGLE : NOT_MINE),
    ];
    draw(
      part(
        h('p', {}, h('strong', {}, `Zapnutý ${sinceWords(stands.since)}. `), byGoogle ? 'Ke správě účtů chce aplikace kód. Při přihlášení přes Google se na něj neptá.' : 'Při přihlášení se aplikace po hesle zeptá na kód.'),
        isUnseen
          ? h('p', { class: 'error', role: 'alert' }, 'Záložní kódy vznikly, ale nikdo nepotvrdil, že je má. Vytvoř si nové.')
          : h('p', { class: left <= FEW && 'error' }, left === 0 ? 'Záložní kódy už došly, vytvoř si nové.' : `Zbývá ti ${plural(left, 'záložní kód', 'záložní kódy', 'záložních kódů')}.`)),
      byGoogle && !byGoogle.holds()
        ? part(h('h2', {}, 'Nové záložní kódy a\u00a0vypnutí'), proveForm(), lost)
        : part(renewing, ending, lost));
  };

  await load();
  return h('section', { class: 'plain-page second-step' },
    h('h1', {}, 'Druhý krok přihlášení'),
    box,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
