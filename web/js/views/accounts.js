// Who may log in and how much the app is used, for an administrator. What the
// others eat is not to be seen from here, nor anywhere else.

import * as api from '../api.js';
import { cancel, confirmed, fill, h, icon, notice, sheet } from '../dom.js';
import { field, form, NEW_PASSWORD, PASSWORD_RULE } from '../form.js';
import { megabytes } from '../format.js';
import { googleProof, proveForm } from '../google.js';
import { explained } from '../one-time.js';
import { proofOf } from '../proof.js';
import { presetName } from '../models.js';
import { Changed, pick, saveOver } from '../saved.js';
import { costWords, lastUse, priceHint, useWords } from '../spending.js';

const secret = (id) => h('input', { id, type: 'text', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', required: true, ...NEW_PASSWORD });
const nameInput = () => h('input', { id: 'account-name', required: true, maxlength: 40, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
const emailInput = (value = '') => h('input', { id: 'google-email', type: 'email', value, required: true, maxlength: 254, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false' });
const EMAIL_HINT = 'Přesně ten, kterým se hlásí ke Googlu. Kdo má ten účet, dostane se sem: zkontroluj každé písmeno. Zvi adresu @gmail.com nebo firemní u\u00a0Googlu, za jiné Google neručí. Pozvánka platí 14\u00a0dní.';
const PASSWORD_HINT = `${PASSWORD_RULE} Předej ho a řekni, ať si ho v nastavení změní.`;

export async function accounts({ session }) {
  const me = session().user;
  if (me.role !== 'admin') throw new api.ApiError('Účty spravuje jen správce.', 403);
  const { google } = session();
  const isOnlyGoogle = google === 'only';
  let [all, use, own, stands] = await Promise.all([api.accounts(), api.activity(), api.secondStep(), isOnlyGoogle ? api.google() : null]);
  const byGoogle = googleProof(stands?.proved ?? 0);
  /** Asks who is doing this, see `proofOf`. */
  const myProof = (id) => proofOf(me, id, { needsCode: own.state === 'on', hasPassword: !isOnlyGoogle, hint: 'Aby to za tebe neudělal někdo, komu se dostane do ruky tvůj telefon.' });
  /** Work with a proof, whose refusal is said in words that help. */
  const proved = (work) => async () => {
    try {
      await work();
    } catch (problem) {
      if (!isOnlyGoogle || problem.code !== 'proof_needed') throw explained(problem);
      byGoogle.end();
      throw new api.ApiError('Potvrzení přes Google už vypršelo. Zavři to a\u00a0začni znovu.', problem.status, problem.code);
    }
  };
  /**
   * Opens a sheet with a proof. Without passwords the person goes to Google
   * first: the page is lost by that, so before anything is written.
   */
  const guarded = (open) => () => {
    if (!isOnlyGoogle || byGoogle.holds()) return open();
    return sheet('Potvrď, že jsi to ty', (close) => [
      proveForm(own.state !== 'on' && h('p', { class: 'hint' }, 'Google se přitom nemusí zeptat na heslo. Kdo drží tvůj odemčený telefon, tím nejspíš projde.')),
      cancel(close),
    ]);
  };
  const list = h('ul', { class: 'accounts' });

  const reload = async (text) => {
    [all, use] = await Promise.all([api.accounts(), api.activity()]);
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
  /** An administrator, so who does it is asked. */
  const blockAdmin = (one, verb, words, done) => sheet(`${verb} účet ${one.name}?`, (close) => {
    const proof = myProof('block-proof');
    return [
      h('p', {}, words),
      form({ button: verb, onsubmit: proved(async () => {
        await change(one, { blocked: !one.blocked }, done, proof.given());
        close();
      }) }, proof.fields),
      cancel(close),
    ];
  });
  const block = async (one) => {
    const done = one.blocked ? `${one.name} se může zase přihlásit.` : `Účet ${one.name} je zablokovaný.`;
    const words = 'Hned se odhlásí a znovu se nepřihlásí. Zápisy zůstanou a účet jde kdykoli odblokovat.';
    if (one.role === 'admin') return guarded(() => (one.blocked
      ? blockAdmin(one, 'Odblokovat', 'Je to správce, bude zase spravovat účty.', done)
      : blockAdmin(one, 'Zablokovat', `Je to správce. ${words}`, done)))();
    if (!one.blocked && !await confirmed(`Zablokovat účet ${one.name}?`, words, 'Zablokovat', 'Nechat')) return undefined;
    return change(one, { blocked: !one.blocked }, done);
  };
  const password = (one) => {
    const next = secret('reset-password');
    const proof = myProof('reset-proof');
    return sheet(`Nové heslo pro ${one.name}`, (close) => [
      form({ button: 'Nastavit heslo', onsubmit: proved(async () => {
        await api.resetPassword(one.id, next.value, proof.given());
        close();
        notice(`Heslo je nastavené, účet se všude odhlásil${one.google ? ' a\u00a0Google je odpojený' : ''}.`);
        await reload();
      }) },
      field('Nové heslo', next, `${PASSWORD_HINT} Druhý krok přihlášení se u\u00a0účtu vypne${one.google ? ` a\u00a0Google ${one.google.email} odpojí` : ''}.`),
      proof.fields),
      cancel(close),
    ]);
  };
  /** Which Google account opens it. */
  const writeGoogle = (one) => {
    const email = emailInput(one.google?.email);
    const proof = myProof('google-proof');
    const write = async (value, text) => {
      await api.writeGoogle(one.id, value, proof.given());
      await reload(text);
    };
    return sheet(`Google pro ${one.name}`, (close) => {
      const saving = form({ button: 'Uložit', onsubmit: proved(async () => {
        await write(email.value, `${one.name} se přihlásí účtem ${email.value.trim()}.`);
        close();
      }) },
      field('E-mail účtu Googlu', email, EMAIL_HINT),
      one.google?.used && h('p', {}, 'Dosavadní účet Googlu přestane platit a\u00a0kdo se jím přihlásil, bude odhlášený.'),
      isOnlyGoogle && h('p', { class: 'hint' }, 'Má-li účet zapnutý druhý krok, uložením se vypne.'),
      proof.fields);
      const removing = one.google && form({ button: isOnlyGoogle ? 'Odebrat, ať se nepřihlásí' : 'Odebrat Google', quiet: true, onsubmit: proved(async () => {
        await write(null, `${one.name} se přes Google nepřihlásí.`);
        close();
      }) });
      return [saving, removing, cancel(close)];
    });
  };
  /** A new account where people log in only by Google. */
  const invite = () => {
    const name = nameInput();
    const email = emailInput();
    const admin = h('input', { type: 'checkbox', id: 'account-admin', role: 'switch' });
    const proof = myProof('new-proof');
    return sheet('Nový účet', (close) => [
      form({ button: 'Přidat účet', onsubmit: proved(async () => {
        try {
          const made = await api.inviteAccount(name.value, email.value, admin.checked ? 'admin' : 'user', proof.given());
          close();
          await reload(`Účet ${made.name} je založený. Přihlásí se přes Google.`);
        } catch (problem) {
          // It may be there from a try whose answer got lost, so the list shows it.
          if (problem instanceof api.Conflict) await reload();
          throw problem;
        }
      }) },
      field('Jméno', name),
      field('E-mail účtu Googlu', email, EMAIL_HINT),
      h('label', { class: 'switch', for: 'account-admin' }, h('span', {}, 'Může spravovat účty'), admin),
      proof.fields),
      cancel(close),
    ]);
  };
  /** What a try without an answer sent: nobody knows whether the account is there. */
  let unsure = null;
  const add = () => {
    const name = nameInput();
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

  const googleWords = (one) => {
    if (!google) return null;
    if (!one.google) return isOnlyGoogle ? 'Bez Googlu, nepřihlásí se' : null;
    const { email, used, ends } = one.google;
    if (used) return `Google: ${email}`;
    return `Google: ${email} (${ends * 1000 > Date.now() ? 'ještě se nepřihlásil' : 'pozvánka vypršela'})`;
  };
  /** The present week in numbers. */
  const useOf = (id) => {
    const found = use.accounts.find((one) => one.id === id);
    if (!found) return null;
    const { used_on: usedOn, week } = found;
    return h('span', { class: 'use' },
      h('span', {},
        h('span', {}, lastUse(usedOn, use.since, session().today)),
        h('span', { class: 'cost' }, costWords(week), icon('open'))),
      h('small', {}, `Tento týden: ${useWords(week, use.since)}`));
  };
  /** What an administrator has set for it, only when it is not as usual. */
  const aiWords = ({ id, daily_analyses: limit }) => {
    if (limit === 0) return 'AI vypnutá';
    const { preset, lost_models: isLost } = use.accounts.find((one) => one.id === id) ?? { preset: 'cheap' };
    return [
      limit !== null && `limit ${limit} za den`,
      preset !== 'cheap' && `rozbory: ${presetName(preset).toLowerCase()}`,
      isLost && 'nastavený model už v\u00a0nabídce není',
    ].filter(Boolean).join(', ');
  };
  const row = (one) => {
    const { id, name, role, blocked, second_step: hasStep } = one;
    const mine = id === me.id;
    return h('li', {},
      // One link for all of it: more numbers and the limits are behind it.
      h('a', { class: 'opens', href: `#/accounts/${id}` },
        h('span', {}, h('strong', {}, name), h('small', {}, [mine && 'to jsi ty', role === 'admin' && 'správce', hasStep && 'druhý krok zapnutý', blocked && 'zablokovaný', aiWords(one)].filter(Boolean).join(', ')), h('small', {}, googleWords(one))),
        useOf(id)),
      !mine && h('div', { class: 'actions' },
        !isOnlyGoogle && h('button', { type: 'button', 'data-focus': `password-${id}`, onclick: () => password(one) }, 'Nové heslo'),
        google && h('button', { type: 'button', 'data-focus': `google-${id}`, onclick: guarded(() => writeGoogle(one)) }, 'Google'),
        h('button', { type: 'button', 'data-focus': `block-${id}`, onclick: () => block(one) }, blocked ? 'Odblokovat' : 'Zablokovat')));
  };
  const size = h('p', { class: 'hint' });
  const draw = () => {
    fill(list, all.map(row));
    const { bytes, photos } = use.database;
    size.textContent = `Databáze má ${megabytes(bytes)}, z\u00a0toho fotky ${megabytes(photos)}.`;
  };
  draw();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Účty'),
    h('p', { class: 'hint' }, 'Tady vidíš jen čísla, jak se účty používají, jídla a\u00a0váhu ne.'),
    isOnlyGoogle && own.state !== 'on' && h('p', { class: 'hint' }, 'Aby účty nemohl měnit ani ten, kdo drží tvůj odemčený telefon, zapni si ', h('a', { href: '#/second-step' }, 'druhý krok'), '.'),
    list,
    h('button', { type: 'button', onclick: isOnlyGoogle ? guarded(invite) : add }, 'Přidat účet'),
    h('div', { class: 'plain-page-part' }, priceHint(use.since), size),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/settings' }, 'Zpět')));
}
