import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { amount, field, form, NEW_PASSWORD, numberOf, PASSWORD_RULE } from '../form.js';
import { sinceWords, unsentWords } from '../format.js';
import { explained } from '../one-time.js';
import { changePerson, loadPerson } from '../person.js';
import { proofOf } from '../proof.js';
import { countUnsent, dropDrafts, leftDraft } from '../queue.js';
import { dietForm } from './diet.js';
import { exportForm } from './export.js';
import { linkWords } from '../google.js';
import { goalWords } from './goal.js';

const STEP = 'Po hesle ještě kód z\u00a0telefonu. Hodí se, když je aplikace dostupná z\u00a0internetu.';
/** Where people log in only by Google, and nobody but administrators has anything to protect by it. */
const STEP_BY_GOOGLE = 'Kód z\u00a0telefonu ke správě účtů. Ochrání ji i\u00a0před tím, kdo drží tvůj odemčený telefon.';
const STEP_ON = 'Po hesle se aplikace zeptá na kód z\u00a0telefonu.';
const STEP_ON_BY_GOOGLE = 'Při přihlášení přes Google se na kód aplikace neptá, jen ke správě účtů.';

/** `guard` takes what to ask before this screen is left, `part` is "password" when that is what to show at once. */
export async function settings({ user, leave, guard, part, session, signal }) {
  let stored = await loadPerson();
  const { google } = session();
  const box = h('section', { class: 'settings' });
  const passwordPart = h('section', {}, h('h2', {}, 'Heslo'));
  // How it stands is asked without holding up the rest.
  const step = h('p', {}, google === 'only' ? STEP_BY_GOOGLE : STEP);
  const stepLink = h('a', { class: 'button', href: '#/second-step' }, 'Nastavit druhý krok');
  const stepPart = h('section', { hidden: google === 'only' && user.role !== 'admin' },
    h('h2', {}, 'Druhý krok přihlášení'),
    step,
    stepLink);
  const googleSays = h('p', {}, 'Zjišťuju, jestli je připojený…');
  /** Also with Google off on the server: a link stays there and opens the account as soon as it is on again. */
  const googlePart = h('section', { hidden: !google },
    h('h2', {}, 'Přihlášení přes Google'),
    googleSays,
    h('a', { class: 'button', href: '#/google' }, google === 'only' ? 'O připojeném účtu' : 'Nastavit Google'));
  /** In the form of a new password: whoever knew the old one may have added a Google account of theirs. */
  const googleAsks = h('div', { class: 'more-fields' });
  const unlinking = h('input', { type: 'checkbox', id: 'unlink-google', role: 'switch', onchange: () => drawCode() });
  /** Only for taking Google away, a new password alone does not ask for it. */
  const code = proofOf(user, 'unlink', { needsCode: true, hasPassword: false });
  const codeAsks = h('div', { class: 'more-fields' });
  let hasStep = false;
  const drawCode = () => fill(codeAsks, hasStep && unlinking.checked && code.fields);
  /** The settings do not wait for it, they have to open without a signal too. */
  const loadGoogle = async () => {
    let link;
    try {
      ({ link } = await api.google());
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || problem instanceof api.LoginNeeded) throw problem;
      // Where Google is off it opens nothing now.
      if (!google) return;
      googleSays.textContent = 'Teď se nedá zjistit, jestli je připojený.';
      unlinking.checked = false;
      // Else a new password would look like the end of every other way in.
      fill(googleAsks,
        h('p', {}, 'Nepodařilo se zjistit, jestli je připojený Google. Pokud je, otevře účet i\u00a0po změně hesla.'),
        h('button', { type: 'button', class: 'link', 'data-focus': 'google-again', onclick: loadGoogle }, 'Zjistit znovu'));
      return;
    }
    const isLinked = Boolean(link?.used);
    if (!google) googlePart.hidden = !isLinked;
    googleSays.textContent = isLinked ? `Připojený: ${linkWords(link)}.${google ? '' : ' Teď tu přihlášení přes Google nefunguje.'}` : 'Místo hesla jen vybereš svůj účet Googlu.';
    unlinking.checked = false;
    fill(googleAsks, isLinked && [
      h('p', {}, `Účet otevře i\u00a0Google ${linkWords(link)}${google ? '' : ', až tu zase bude fungovat'}. Nové heslo na tom nic nezmění.`),
      h('label', { class: 'switch', for: 'unlink-google' }, h('span', {}, 'Odpojit tenhle Google'), unlinking),
      codeAsks,
    ]);
    drawCode();
  };
  const draw = () => {
    const diet = dietForm(() => stored, { enabled: stored.profile.diet.enabled, button: 'Uložit dietu', done: saved });
    guard(async () => !diet.changed()
      || confirmed('Odejít bez uložení?', 'Změny diety ještě nejsou uložené.', 'Odejít', 'Zůstat'));
    fill(box,
      h('h1', {}, 'Nastavení'),
      h('section', {},
        h('h2', {}, 'Nápověda'),
        h('p', {}, 'Co dělá které tlačítko, odkud se berou čísla a kam se co posílá.'),
        h('a', { class: 'button', href: '#/help' }, 'Otevřít nápovědu')),
      h('section', {},
        h('h2', {}, 'Dieta'),
        diet.element),
      h('section', {},
        h('h2', {}, 'Cíl'),
        h('p', {}, goalWords(stored)),
        h('a', { class: 'button', href: '#/goal' }, stored.profile.goal ? 'Změnit cíl' : 'Nastavit cíl')),
      h('section', {}, h('h2', {}, 'Měřítko na fotkách'), handForm()),
      h('section', {},
        h('h2', {}, 'Rychlý zápis z\u00a0iPhonu'),
        h('p', {}, 'Zapiš jídlo z\u00a0foťáku nebo ze Sdílet, aniž otevřeš aplikaci.'),
        h('a', { class: 'button', href: '#/shortcuts' }, 'Klíč a\u00a0návod')),
      h('section', {}, h('h2', {}, 'Moje data'), exportForm()),
      h('section', {},
        h('h2', {}, 'Přístup ke čtení'),
        h('p', {}, 'Klíč, se kterým si program na tvém počítači přečte tvoje jídla a\u00a0fotky. Bez hesla a\u00a0jen na čas.'),
        h('a', { class: 'button', href: '#/reading-keys' }, 'Klíč ke čtení')),
      h('section', {},
        h('h2', {}, 'Spotřeba AI'),
        h('p', {}, 'Kolik rozborů a za kolik, a co z toho vidí správce.'),
        h('a', { class: 'button', href: '#/spending' }, 'Zobrazit spotřebu')),
      google !== 'only' && passwordPart,
      googlePart,
      stepPart,
      h('section', {},
        h('h2', {}, 'Účet'),
        h('p', {}, `Přihlášený účet: ${user.name}`),
        user.role === 'admin' && h('a', { class: 'button', href: '#/accounts' }, 'Spravovat účty'),
        h('button', { type: 'button', onclick: logOutOthers }, 'Odhlásit ostatní zařízení'),
        h('button', { type: 'button', onclick: logOut }, 'Odhlásit')),
      h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na den')));
  };
  const saved = (next) => {
    stored = next;
    // The other forms keep what is typed in them, only the revision is new.
    notice('Uloženo.');
  };

  const handForm = () => {
    const { hand_cm: length } = stored.profile;
    const hand = amount('hand', length, { unit: 'cm', maxlength: 5 });
    const save = async () => {
      const value = hand.value.trim() === '' ? null : numberOf(hand);
      if (Number.isNaN(value)) throw new api.ApiError('Délku ruky zadej v centimetrech, třeba 18,5.', 422);
      saved(await changePerson({ hand_cm: value }));
    };
    return form({ button: 'Uložit délku', quiet: true, onsubmit: save },
      field('Délka ruky (cm)', hand, 'Od zápěstí po špičku prostředníčku. Ruka na fotce je měřítko porce, bez zadané délky se počítá s\u00a0průměrnou, asi 19\u00a0cm. Nepovinné, vyplň ji, když máš ruku kratší nebo delší.'));
  };

  const passwordForm = () => {
    const secret = (id, autocomplete, more) => h('input', { type: 'password', id, autocomplete, required: true, ...more });
    const old = secret('old-password', 'current-password');
    const next = secret('new-password', 'new-password', NEW_PASSWORD);
    const save = async () => {
      const isUnlinked = unlinking.checked;
      try {
        await api.changePassword(old.value, next.value, isUnlinked, isUnlinked && hasStep ? code.given() : {});
      } catch (problem) {
        if (problem.code !== 'code_needed') throw explained(problem);
        // It was turned on elsewhere, or nobody could say so yet.
        hasStep = true;
        drawCode();
        throw new api.ApiError('Doplň ještě kód druhého kroku.', problem.status, problem.code);
      }
      old.value = '';
      next.value = '';
      notice(isUnlinked ? 'Heslo je změněné a\u00a0Google odpojený.' : 'Heslo je změněné.');
      if (isUnlinked) await loadGoogle();
    };
    return form({ button: 'Změnit heslo', quiet: true, onsubmit: save },
      // So that a password manager knows whose password it is.
      h('input', { type: 'text', autocomplete: 'username', value: user.name, hidden: true, readonly: true }),
      field('Současné heslo', old),
      field('Nové heslo', next, `${PASSWORD_RULE} Ostatní zařízení se odhlásí a klíče pro Zkratky v\u00a0iPhonu i\u00a0ke čtení se zruší.`),
      googleAsks);
  };

  const logOutOthers = async () => {
    const hasKeys = (await Promise.all([api.shortcutKeys(), api.readingKeys()])).flat().length > 0;
    const ending = h('input', { type: 'checkbox', id: 'end-keys', role: 'switch' });
    if (!await confirmed('Odhlásit ostatní zařízení?', 'Odhlásí se všude kromě tohohle zařízení. Co v\u00a0nich ještě čeká na odeslání, tam zůstane do dalšího přihlášení.', 'Odhlásit ostatní', 'Nechat',
      { more: hasKeys && h('label', { class: 'switch', for: 'end-keys' }, h('span', {}, 'Zrušit i\u00a0klíče pro Zkratky v\u00a0iPhonu a\u00a0ke čtení'), ending) })) return;
    await api.logOutOthers(ending.checked);
    notice(ending.checked ? 'Ostatní zařízení jsou odhlášená a\u00a0klíče zrušené.' : 'Ostatní zařízení jsou odhlášená.');
  };
  const logOut = async () => {
    const waiting = unsentWords(await countUnsent());
    const draft = await leftDraft('meal', 'question', 'hand', 'recipe', 'photo');
    const text = [
      waiting && `Ještě není odesláno: ${waiting}. Zůstane to v tomhle telefonu a odešle se, až se zase přihlásíš.`,
      draft && `${{ question: 'Rozepsaný dotaz', recipe: 'Rozepsaný recept' }[draft.kind] ?? 'Rozepsané jídlo'}${draft.small ? ' i s fotkou' : ''} se zahodí.`,
    ].filter(Boolean).join(' ');
    if (text && !await confirmed('Odhlásit?', text, 'Odhlásit', 'Zůstat')) return;
    await api.logOut();
    await dropDrafts();
    await leave();
  };

  if (google !== 'only') passwordPart.append(passwordForm());
  draw();
  loadGoogle();
  api.secondStep().then(({ state, since }) => {
    if (state !== 'on') return;
    hasStep = true;
    drawCode();
    stepPart.hidden = false;
    fill(step, h('strong', {}, `Zapnutý ${sinceWords(since)}. `), google === 'only' ? STEP_ON_BY_GOOGLE : STEP_ON, ' Zapnul ho někdo jiný? Otevři Kódy a\u00a0vypnutí.');
    stepLink.textContent = 'Kódy a\u00a0vypnutí';
  }).catch((problem) => { if (!(problem instanceof api.ApiError)) throw problem; });
  if (part === 'password' && google !== 'only') requestAnimationFrame(() => {
    if (signal.aborted) return;
    passwordPart.scrollIntoView({ block: 'start' });
    passwordPart.querySelector('#old-password').focus({ preventScroll: true });
  });
  return box;
}
