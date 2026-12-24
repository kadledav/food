// Who may log in, for an administrator. What the others eat is not to be seen
// from here, nor anywhere else.

import * as api from '../api.js';
import { confirmed, fill, h, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';

const secret = (id) => h('input', { id, type: 'text', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', required: true, minlength: 8, maxlength: 200 });
const PASSWORD_HINT = 'Aspoň 8 znaků. Předej ho a řekni, ať si ho v nastavení změní.';

export async function accounts({ session }) {
  const me = session().user;
  if (me.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  let all = await api.accounts();
  const list = h('ul', { class: 'accounts' });

  const reload = async (text) => {
    all = await api.accounts();
    draw();
    if (text) notice(text);
  };
  const change = async ({ id, revision, role, blocked }, changes, text) => {
    try {
      await api.changeAccount(id, { revision, role, blocked, ...changes });
    } catch (problem) {
      if (!(problem instanceof api.Conflict)) throw problem;
      await reload('Účet se mezitím změnil, zkus to znovu.');
      return;
    }
    await reload(text);
  };
  const block = async (one) => {
    if (one.blocked) return change(one, { blocked: false }, `${one.name} se může zase přihlásit.`);
    if (!await confirmed(`Zablokovat účet ${one.name}?`, 'Hned se odhlásí a znovu se nepřihlásí. Zápisy zůstanou a účet jde kdykoli odblokovat.', 'Zablokovat', 'Nechat')) return undefined;
    return change(one, { blocked: true }, `Účet ${one.name} je zablokovaný.`);
  };
  const password = (one) => {
    const next = secret('reset-password');
    return sheet(`Nové heslo pro ${one.name}`, (close) => [
      form({ button: 'Nastavit heslo', onsubmit: async () => {
        await api.resetPassword(one.id, next.value);
        close();
        notice('Heslo je nastavené, účet se všude odhlásil.');
      } }, field('Nové heslo', next, PASSWORD_HINT)),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ]);
  };
  const add = () => {
    const name = h('input', { id: 'account-name', required: true, maxlength: 40, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
    const first = secret('account-password');
    const admin = h('input', { type: 'checkbox', id: 'account-admin', role: 'switch' });
    return sheet('Nový účet', (close) => [
      form({ button: 'Přidat účet', onsubmit: async () => {
        const made = await api.addAccount(name.value.trim(), first.value, admin.checked ? 'admin' : 'user');
        close();
        await reload(`Účet ${made.name} je založený.`);
      } },
      field('Jméno', name),
      field('Heslo', first, PASSWORD_HINT),
      h('label', { class: 'switch', for: 'account-admin' }, h('span', {}, 'Může spravovat účty'), admin)),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ]);
  };

  const row = (one) => {
    const { id, name, role, blocked } = one;
    const mine = id === me.id;
    return h('li', {},
      h('p', {}, h('strong', {}, name), h('small', {}, [mine && 'to jsi ty', role === 'admin' && 'správce', blocked && 'zablokovaný'].filter(Boolean).join(', '))),
      !mine && h('div', { class: 'actions' },
        h('button', { type: 'button', 'data-focus': `password-${id}`, onclick: () => password(one) }, 'Nové heslo'),
        h('button', { type: 'button', 'data-focus': `block-${id}`, onclick: () => block(one) }, blocked ? 'Odblokovat' : 'Zablokovat')));
  };
  const draw = () => fill(list, all.map(row));
  draw();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Účty'),
    h('p', { class: 'hint' }, 'Jídelníček, fotky a váhu každého účtu vidí jen jeho vlastník, správce ne.'),
    list,
    h('button', { type: 'button', onclick: add }, 'Přidat účet'),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
