import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { amount, field, form } from '../form.js';
import { parsed, unsentWords } from '../format.js';
import { changePerson, loadPerson } from '../person.js';
import { countUnsent, dropDrafts, leftDraft } from '../queue.js';
import { dietForm } from './diet.js';
import { exportForm } from './export.js';
import { goalWords } from './goal.js';

/** `guard` takes what to ask before this screen is left. */
export async function settings({ user, leave, guard, session }) {
  let stored = await loadPerson();
  const { google } = session();
  const box = h('section', { class: 'settings' });
  const draw = () => {
    const diet = dietForm(() => stored, { enabled: stored.profile.diet.enabled, button: 'Uložit dietu', done: saved });
    guard(async () => !diet.changed()
      || confirmed('Odejít bez uložení?', 'Změny diety ještě nejsou uložené.', 'Odejít', 'Zůstat'));
    fill(box,
      h('h1', {}, 'Nastavení'),
      h('section', {},
        h('h2', {}, 'Dieta'),
        diet.element),
      h('section', {},
        h('h2', {}, 'Cíl'),
        h('p', {}, goalWords(stored)),
        h('a', { class: 'button', href: '#/cil' }, stored.profile.goal ? 'Změnit cíl' : 'Nastavit cíl')),
      h('section', {}, h('h2', {}, 'Měřítko na fotkách'), handForm()),
      h('section', {}, h('h2', {}, 'Moje data'), exportForm()),
      google !== 'only' && h('section', {}, h('h2', {}, 'Heslo'), passwordForm()),
      google && h('section', {},
        h('h2', {}, 'Přihlášení přes Google'),
        google === 'also' && h('p', {}, 'Místo hesla jen vybereš svůj účet Googlu.'),
        h('a', { class: 'button', href: '#/google' }, google === 'also' ? 'Nastavit Google' : 'Který účet je připojený')),
      google !== 'only' && h('section', {},
        h('h2', {}, 'Druhý krok přihlášení'),
        h('p', {}, 'Po hesle ještě kód z\u00a0telefonu. Hodí se, když je aplikace dostupná z\u00a0internetu.'),
        h('a', { class: 'button', href: '#/druhy-krok' }, 'Nastavit druhý krok')),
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
    const next = secret('new-password', 'new-password', { minlength: 8, maxlength: 200 });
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
      field('Nové heslo', next, 'Aspoň 8 znaků. Ostatní zařízení se odhlásí.'));
  };

  const logOut = async () => {
    const waiting = unsentWords(await countUnsent());
    const draft = await leftDraft('meal', 'question', 'hand', 'recipe');
    const text = [
      waiting && `Ještě není odesláno: ${waiting}. Zůstane to v tomhle telefonu a odešle se, až se zase přihlásíš.`,
      draft && `${{ question: 'Rozepsaný dotaz', recipe: 'Rozepsaný recept' }[draft.kind] ?? 'Rozepsané jídlo'}${draft.small ? ' i s fotkou' : ''} se zahodí.`,
    ].filter(Boolean).join(' ');
    if (text && !await confirmed('Odhlásit?', text, 'Odhlásit', 'Zůstat')) return;
    await api.logOut();
    await dropDrafts();
    await leave();
  };

  draw();
  return box;
}
