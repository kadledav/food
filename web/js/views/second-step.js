// The second step of logging in: turning it on and off, and recovery codes. The
// secret and the codes are nowhere but on this screen: not in the storage of
// the phone, in an address of the app or in a log.

import * as api from '../api.js';
import { copyText } from '../clipboard.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { plural } from '../format.js';
import { digitsInput, explained, recoveryInput } from '../one-time.js';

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
  const { user } = session();
  const box = h('div', { class: 'plain-page-part' });
  const draw = (...content) => {
    if (!signal.aborted) fill(box, content);
  };
  /** So that a password manager knows whose password it is. */
  const whose = () => h('input', { type: 'text', autocomplete: 'username', value: user.name, hidden: true, readonly: true });
  const passwordInput = (id) => h('input', { type: 'password', id, autocomplete: 'current-password', required: true });
  const part = (...content) => h('section', { class: 'panel' }, content);

  /** Draws how it stands on the server; `isUnseen` when there are new recovery codes that did not get here. */
  const drawState = (stands, isUnseen = false) => {
    guard(null);
    if (stands.state === 'on') drawOn(stands, isUnseen);
    else if (stands.state === 'started') drawUnfinished();
    else drawOff();
  };
  const load = async () => drawState(await api.secondStep());
  /**
   * Work of a form that was drawn for the state `from`. An answer may get lost,
   * and a browser may then send the request again by itself, which is refused:
   * only the state on the server says whether the first one has done it.
   */
  const settling = (from, work) => async () => {
    try {
      await work();
    } catch (problem) {
      const isUnclear = problem.unreachable || problem instanceof api.Conflict || problem.code === 'wrong_code';
      const stands = isUnclear ? await api.secondStep().catch(() => from) : from;
      if (stands.state === from.state && stands.recovery_set === from.recovery_set) throw explained(problem, { hasRecovery: from.state === 'on' });
      drawState(stands, stands.state === 'on');
      if (stands.state !== 'on' && problem instanceof api.Conflict) notice(problem.message);
    }
  };

  // ── off ─────────────────────────────────────────────────────────────────

  const startForm = (button) => {
    const password = passwordInput('step-password');
    return form({ button, onsubmit: async () => {
      const { secret } = await api.startSecondStep(password.value);
      drawStarted(secret);
    } }, whose(), field('Heslo', password, 'Pro jistotu ho zadej znovu.'));
  };
  const drawOff = () => draw(
    part(
      h('p', {}, h('strong', {}, 'Vypnutý. '), 'K\u00a0přihlášení stačí jméno a\u00a0heslo.'),
      h('p', {}, 'Když ho zapneš, aplikace chce při přihlášení ještě kód, který ukazuje jen tvůj telefon. Samotné heslo pak cizímu člověku nestačí.'),
      h('p', { class: 'hint' }, 'Zařízení, na kterých už účet přihlášený je, se na kód ptát nebudou.')),
    part(startForm('Zapnout')));

  // ── the secret is given out ─────────────────────────────────────────────

  const confirmForm = () => {
    const code = digitsInput('step-code', () => element.requestSubmit());
    const element = form({ button: 'Dokončit zapnutí', onsubmit: settling({ state: 'started' }, async () => {
      try {
        const { recovery } = await api.confirmSecondStep(code.value);
        drawRecovery('Druhý krok je zapnutý', recovery);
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
        h('p', {}, 'Na iPhonu do Hesel, k\u00a0přihlášení do jídelníčku. Kódy ti pak nabídne sám nad klávesnicí.'),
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

  const drawRecovery = (title, codes) => {
    let isCopied = false;
    const list = h('pre', { class: 'secret recovery', tabindex: 0, oncopy: () => { isCopied = true; } }, codes.join('\n'));
    const copy = async () => {
      const isDone = await copyText(list);
      isCopied ||= isDone;
      notice(isDone ? 'Kódy jsou zkopírované.' : 'Zkopírovat to nejde. Podrž na nich prst a\u00a0zvol Kopírovat.');
    };
    const mayGo = async () => isCopied
      || confirmed('Máš kódy uložené?', 'Podruhé je neuvidíš. Bez nich a\u00a0bez telefonu se nepřihlásíš.', 'Mám', 'Zpět ke kódům');
    guard(mayGo);
    const heading = h('h2', { tabindex: -1 }, title);
    draw(part(
      heading,
      h('p', {}, 'Tohle jsou záložní kódy, kdybys o\u00a0telefon s\u00a0aplikací přišel. Každý tě jednou přihlásí. Ulož si je jinam než do telefonu, podruhé je neuvidíš.'),
      list,
      h('div', { class: 'actions' },
        h('button', { type: 'button', class: 'primary', onclick: copy }, 'Zkopírovat kódy'),
        h('button', { type: 'button', onclick: async () => { if (await mayGo()) await load(); } }, 'Hotovo'))));
    heading.focus({ preventScroll: true });
    scrollTo({ top: 0, behavior: 'instant' });
  };

  // ── on ──────────────────────────────────────────────────────────────────

  const bothForm = (name, options, work) => {
    const password = passwordInput(`${name}-password`);
    const code = recoveryInput(`${name}-code`, 'one-time-code');
    return form({ ...options, quiet: true, onsubmit: work(() => [password.value, code.value]) },
      whose(),
      field('Heslo', password),
      field('Kód', code, 'Z\u00a0aplikace, nebo záložní.'));
  };
  const drawOn = (stands, isUnseen) => {
    const left = stands.recovery_left;
    const renewing = h('details', { open: isUnseen || left <= FEW }, h('summary', {}, 'Nové záložní kódy'),
      h('p', { class: 'hint' }, 'Dosavadní přestanou platit.'),
      bothForm('renew', { button: 'Vytvořit nové kódy' }, (read) => settling(stands, async () => {
        const { recovery } = await api.renewRecoveryCodes(...read());
        drawRecovery('Nové záložní kódy', recovery);
      })));
    const ending = h('details', {}, h('summary', {}, 'Vypnout druhý krok'),
      h('p', { class: 'hint' }, 'K\u00a0přihlášení pak bude stačit heslo. Záložní kódy přestanou platit.'),
      bothForm('off', { button: 'Vypnout' }, (read) => settling(stands, async () => {
        await api.endSecondStep(...read());
        drawOff();
        notice('Druhý krok je vypnutý. Klíč můžeš z\u00a0aplikace smazat.');
      })));
    draw(
      part(
        h('p', {}, h('strong', {}, 'Zapnutý. '), 'Při přihlášení se aplikace po hesle zeptá na kód.'),
        isUnseen && h('p', { class: 'error', role: 'alert' }, 'Nové záložní kódy vznikly, ale nedorazily sem. Vytvoř si další.'),
        h('p', { class: left <= FEW && 'error' }, left === 0 ? 'Záložní kódy už došly, vytvoř si nové.' : `Zbývá ti ${plural(left, 'záložní kód', 'záložní kódy', 'záložních kódů')}.`)),
      part(renewing, ending));
  };

  await load();
  return h('section', { class: 'plain-page second-step' },
    h('h1', {}, 'Druhý krok přihlášení'),
    box,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
