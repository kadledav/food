import * as api from '../api.js';
import { confirmed, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { number, parsed, plural } from '../format.js';
import { unsent } from '../queue.js';
import { dietForm } from './diet.js';

export async function settings({ user, leave }) {
  let stored = await api.profile();
  const box = h('section', { class: 'settings' });
  const draw = () => {
    box.replaceChildren(
      h('h1', {}, 'Nastavení'),
      h('section', {},
        h('h2', {}, 'Dieta'),
        dietForm(() => stored, { enabled: stored.profile.diet.enabled, button: 'Uložit dietu', done: saved })),
      h('section', {}, h('h2', {}, 'Měřítko na fotkách'), handForm()),
      h('section', {}, h('h2', {}, 'Heslo'), passwordForm()),
      h('section', {},
        h('h2', {}, 'Účet'),
        h('p', {}, `Přihlášený účet: ${user.name}`),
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
    const hand = h('input', { id: 'hand', inputmode: 'decimal', maxlength: 5, autocomplete: 'off', value: length == null ? '' : number(length) });
    const save = async () => {
      const value = hand.value.trim() === '' ? null : parsed(hand.value);
      if (Number.isNaN(value)) throw new api.ApiError('Délku ruky zadej v centimetrech, třeba 18,5.', 422);
      saved(await api.saveProfile(stored.revision, { ...stored.profile, hand_cm: value }));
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
    const waiting = unsent().length;
    if (waiting > 0) {
      const text = `${plural(waiting, 'jídlo ještě není odeslané', 'jídla ještě nejsou odeslaná', 'jídel ještě není odeslaných')}. Zůstanou v tomhle telefonu a odešlou se, až se zase přihlásíš.`;
      if (!await confirmed('Odhlásit?', text, 'Odhlásit', 'Zůstat')) return;
    }
    await api.logOut();
    await leave();
  };

  draw();
  return box;
}
