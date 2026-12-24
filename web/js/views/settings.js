import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { amount, field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';
import { parsed, unsentWords } from '../format.js';
import { changePerson, loadPerson } from '../person.js';
import { countUnsent, dropDrafts, leftDraft } from '../queue.js';
import { dietForm } from './diet.js';
import { exportForm } from './export.js';
import { goalWords } from './goal.js';

const STEP = 'Po hesle ještě kód z\u00a0telefonu. Hodí se, když je aplikace dostupná z\u00a0internetu.';

/** `guard` takes what to ask before this screen is left, `part` is "heslo" when that is what to show at once. */
export async function settings({ user, leave, guard, part, signal }) {
  let stored = await loadPerson();
  const box = h('section', { class: 'settings' });
  const passwordPart = h('section', {}, h('h2', {}, 'Heslo'));
  // How it stands is asked without holding up the rest.
  const step = h('p', {}, STEP);
  const stepLink = h('a', { class: 'button', href: '#/druhy-krok' }, 'Nastavit druhý krok');
  const draw = () => {
    const diet = dietForm(() => stored, { enabled: stored.profile.diet.enabled, button: 'Uložit dietu', done: saved });
    guard(async () => !diet.changed()
      || confirmed('Odejít bez uložení?', 'Změny diety ještě nejsou uložené.', 'Odejít', 'Zůstat'));
    box.replaceChildren(
      h('h1', {}, 'Nastavení'),
      h('section', {},
        h('h2', {}, 'Dieta'),
        diet.element),
      h('section', {},
        h('h2', {}, 'Cíl'),
        h('p', {}, goalWords(stored)),
        h('a', { class: 'button', href: '#/cil' }, stored.profile.goal ? 'Změnit cíl' : 'Nastavit cíl')),
      h('section', {}, h('h2', {}, 'Měřítko na fotkách'), handForm()),
      h('section', {},
        h('h2', {}, 'Rychlý zápis z\u00a0iPhonu'),
        h('p', {}, 'Zapiš jídlo z\u00a0foťáku nebo ze Sdílet, aniž otevřeš aplikaci.'),
        h('a', { class: 'button', href: '#/zkratky' }, 'Klíč a\u00a0návod')),
      h('section', {}, h('h2', {}, 'Moje data'), exportForm()),
      passwordPart,
      h('section', {},
        h('h2', {}, 'Druhý krok přihlášení'),
        step, stepLink),
      h('section', {},
        h('h2', {}, 'Účet'),
        h('p', {}, `Přihlášený účet: ${user.name}`),
        user.role === 'admin' && h('a', { class: 'button', href: '#/ucty' }, 'Spravovat účty'),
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
    const hand = amount('hand', length, { maxlength: 5 });
    const save = async () => {
      const value = hand.value.trim() === '' ? null : parsed(hand.value);
      if (Number.isNaN(value)) throw new api.ApiError('Délku ruky zadej v centimetrech, třeba 18,5.', 422);
      saved(await changePerson({ hand_cm: value }));
    };
    return form({ button: 'Uložit délku', quiet: true, onsubmit: save },
      field('Délka ruky (cm)', hand, 'Od zápěstí po špičku prostředníčku. Když je ruka na fotce, odhad porce bude přesnější. Nepovinné.'));
  };

  const passwordForm = () => {
    const secret = (id, autocomplete, more) => h('input', { type: 'password', id, autocomplete, required: true, ...more });
    const old = secret('old-password', 'current-password');
    const next = secret('new-password', 'new-password', NEW_PASSWORD);
    const save = async () => {
      await api.changePassword(old.value, next.value);
      old.value = '';
      next.value = '';
      notice('Heslo je změněné.');
    };
    return form({ button: 'Změnit heslo', quiet: true, onsubmit: save },
      // So that a password manager knows whose password it is.
      h('input', { type: 'text', autocomplete: 'username', value: user.name, hidden: true, readonly: true }),
      field('Současné heslo', old),
      field('Nové heslo', next, `${PASSWORD_RULE} Ostatní zařízení se odhlásí a klíče pro Zkratky v\u00a0iPhonu se zruší.`));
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

  passwordPart.append(passwordForm());
  draw();
  api.secondStep().then(({ state }) => {
    if (state !== 'on') return;
    fill(step, h('strong', {}, 'Zapnutý. '), 'Po hesle se aplikace zeptá na kód z\u00a0telefonu.');
    stepLink.textContent = 'Kódy a\u00a0vypnutí';
  }).catch((problem) => { if (!(problem instanceof api.ApiError)) throw problem; });
  if (part === 'heslo') requestAnimationFrame(() => {
    if (signal.aborted) return;
    passwordPart.scrollIntoView({ block: 'start' });
    passwordPart.querySelector('#old-password').focus({ preventScroll: true });
  });
  return box;
}
