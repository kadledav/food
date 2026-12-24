// Who may log in, for an administrator. What the others eat is not to be seen
// from here, nor anywhere else.

import * as api from '../api.js';
import { cancel, confirmed, fill, h, notice, sheet } from '../dom.js';
import { field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';
import { explained } from '../one-time.js';
import { proofOf } from '../proof.js';
import { Changed, pick, saveOver } from '../saved.js';

const secret = (id) => h('input', { id, type: 'text', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', required: true, ...NEW_PASSWORD });
const PASSWORD_HINT = `${PASSWORD_RULE} Předej ho a řekni, ať si ho v nastavení změní.`;

export async function accounts({ session }) {
  const me = session().user;
  if (me.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  let [all, own] = await Promise.all([api.accounts(), api.secondStep()]);
  /** Asks who is doing this, see `proofOf`. */
  const myProof = (id) => proofOf(me, id, { needsCode: own.state === 'on', hint: 'Aby to za tebe neudělal někdo, komu se dostane do ruky tvůj telefon.' });
  /** Work with a proof, whose refusal is said in words that help. */
  const proved = (work) => async () => {
    try {
      await work();
    } catch (problem) {
      throw explained(problem);
    }
  };
  const list = h('ul', { class: 'accounts' });

  const reload = async (text) => {
    all = await api.accounts();
    draw();
    if (text) notice(text);
  };
  const change = async ({ id, revision, role, blocked }, changes, text, proof) => {
    try {
      await saveOver({
        revision,
        sent: changes,
        save: () => api.changeAccount(id, { revision, role, blocked, ...changes, proof }),
        load: async () => pick(await api.accounts(), id, 'Tenhle účet už neexistuje.'),
      });
    } catch (problem) {
      if (!(problem instanceof Changed)) throw problem;
      await reload('Účet se mezitím změnil, zkus to znovu.');
      return;
    }
    await reload(text);
  };
  /** Back as an administrator, so who does it is asked. */
  const unblockAdmin = (one) => sheet(`Odblokovat účet ${one.name}?`, (close) => {
    const proof = myProof('unblock');
    return [
      h('p', {}, 'Je to správce, bude zase spravovat účty.'),
      form({ button: 'Odblokovat', onsubmit: proved(async () => {
        await change(one, { blocked: false }, `${one.name} se může zase přihlásit.`, proof.given());
        close();
      }) }, proof.fields),
      cancel(close),
    ];
  });
  const block = async (one) => {
    if (one.blocked && one.role === 'admin') return unblockAdmin(one);
    if (one.blocked) return change(one, { blocked: false }, `${one.name} se může zase přihlásit.`);
    if (!await confirmed(`Zablokovat účet ${one.name}?`, 'Hned se odhlásí a znovu se nepřihlásí. Zápisy zůstanou a účet jde kdykoli odblokovat.', 'Zablokovat', 'Nechat')) return undefined;
    return change(one, { blocked: true }, `Účet ${one.name} je zablokovaný.`);
  };
  const password = (one) => {
    const next = secret('reset-password');
    const proof = myProof('reset-proof');
    return sheet(`Nové heslo pro ${one.name}`, (close) => [
      form({ button: 'Nastavit heslo', onsubmit: proved(async () => {
        await api.resetPassword(one.id, next.value, proof.given());
        close();
        notice('Heslo je nastavené, účet se všude odhlásil.');
      }) },
      field('Nové heslo', next, `${PASSWORD_HINT} Druhý krok přihlášení se u\u00a0účtu vypne.`),
      proof.fields),
      cancel(close),
    ]);
  };
  /** What a try without an answer sent: nobody knows whether the account is there. */
  let unsure = null;
  const add = () => {
    const name = h('input', { id: 'account-name', required: true, maxlength: 40, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
    const first = secret('account-password');
    const admin = h('input', { type: 'checkbox', id: 'account-admin', role: 'switch', onchange: () => ask(admin.checked) });
    const proof = myProof('new-proof');
    const asked = h('div', { class: 'more-fields' });
    let isAsked = false;
    /** Asks who is doing this only when the server wants to know. */
    const ask = (isNeeded) => {
      isAsked = isNeeded;
      fill(asked, isNeeded ? proof.fields : []);
    };
    /** The account is there from a try whose answer got lost; what was changed in the sheet since then holds. */
    const correct = async (made, wanted) => {
      const isRaised = made.role !== wanted.role && wanted.role === 'admin';
      if ((isRaised || wanted.password !== unsure.password) && !isAsked) {
        ask(true);
        throw new api.ApiError(`Účet ${made.name} už vznikl. Aby pro něj platilo, co je tu teď, zadej i svoje heslo.`);
      }
      if (made.role !== wanted.role) await api.changeAccount(made.id, { revision: made.revision, role: wanted.role, blocked: made.blocked, proof: isRaised ? proof.given() : undefined });
      if (wanted.password !== unsure.password) await api.resetPassword(made.id, wanted.password, proof.given());
      return made;
    };
    const make = async () => {
      const wanted = { name: name.value.trim(), password: first.value, role: admin.checked ? 'admin' : 'user' };
      const made = unsure && (await api.accounts()).find((one) => one.name === unsure.name && !all.some(({ id }) => id === one.id));
      if (made?.name === wanted.name) return correct(made, wanted);
      try {
        return await api.addAccount(wanted.name, wanted.password, wanted.role, isAsked ? proof.given() : undefined);
      } catch (problem) {
        if (problem.unreachable) unsure = wanted;
        // So that the one with this name is to be seen in the list.
        if (problem instanceof api.Conflict) await reload();
        throw problem;
      }
    };
    return sheet('Nový účet', (close) => [
      form({ button: 'Přidat účet', onsubmit: proved(async () => {
        const made = await make();
        close();
        await reload(`Účet ${made.name} je založený.`);
      }) },
      field('Jméno', name),
      field('Heslo', first, PASSWORD_HINT),
      h('label', { class: 'switch', for: 'account-admin' }, h('span', {}, 'Může spravovat účty'), admin),
      asked),
      cancel(close),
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
