// "Můžu tohle?": one question and its answer, a dish or a whole menu.

import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, icon, notice, sheet } from '../dom.js';
import { brief, clock, grams, kcal, momentOf, now, said, tied } from '../format.js';
import { balance, contents, fatRange, impact, questionTitle, status, thumbnail } from '../parts.js';
import { PORTIONS, portionOf } from '../portion.js';
import * as questions from '../questions.js';
import { discard, queue, ready, send, tryAgain, unsent } from '../queue.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
import { unsentThumbnail } from '../unsent.js';
import { advice, fitting, reasonOf, shortAdvice } from '../verdict.js';

/** After this long the answer is reminded to be an old one. */
const OLD_MS = 2 * 3_600_000;
const PORTION_NAMES = { 0.5: 'půlka porce', 1: 'celá porce', 1.5: 'porce a\u00a0půl', 2: 'dvě porce' };

/** `name` is the number of the question, or its key until the server gives it one. */
export async function question({ name, session, signal }) {
  const { analyses } = session();
  let id = /^\d+$/.test(name) ? Number(name) : questions.idOf(name);
  const job = () => unsent('question').find(({ key }) => key === name);
  if (id === null) await ready();
  if (id === null && !job()) throw new api.ApiError('Tenhle dotaz už neexistuje.', 404);
  /** The address outlives the key, which only this phone knows. */
  const settleAddress = () => history.replaceState(null, '', `#/dotaz/${id}`);
  if (id !== null && String(id) !== name) settleAddress();
  let shown = id === null ? null : questions.known(id) ?? await questions.load(id);
  let offline = false;
  /** Entries made of the dishes, by their numbers; null for one that is gone. */
  const eaten = new Map();
  /** Positions of the dishes with an open detail. */
  const open = new Set();
  /** The order of the first look, so that dishes do not jump under the finger. */
  let order = { revision: null, positions: [] };

  const top = h('header', { class: 'answer-top' });
  const answer = h('div', { class: 'answer-body' });
  const again = repeating(async (request) => {
    changed(await questions.again(id, { revision: shown.revision, ...request }).catch(async (problem) => {
      if (!(problem instanceof api.Conflict)) throw problem;
      await refresh();
      throw new api.ApiError('Dotaz se mezitím změnil. Teď je tu nový stav, zkus to znovu.', problem.status);
    }));
    scrollTo({ top: 0, behavior: 'instant' });
  });
  const end = h('p', { class: 'entry-remove' });
  const bar = h('nav', { class: 'bar answer-bar', 'aria-label': 'Co dál' });
  const element = h('article', { class: 'answer' }, top, answer, again.element, end, bar);

  const isEaten = (dish) => dish.entry_id !== null && eaten.get(dish.entry_id) !== null;
  const eating = (dish) => unsent('dish').find((one) => one.question.id === id && one.dish.position === dish.position);

  const eat = (dish) => sheet('Kolik si dáš?', (close) => {
    const hint = dish.verdict && fitting(dish.verdict);
    const choose = async (factor) => {
      close();
      if (isEaten(dish) || eating(dish)) return;
      const { safe } = await send({
        kind: 'dish', factor, moment: now(),
        question: { id, revision: shown.revision },
        dish: { position: dish.position, title: dish.title, flags: dish.flags, items: dish.items },
      });
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.');
    };
    return [
      h('p', {}, h('strong', {}, tied(dish.title))),
      hint && h('p', {}, hint),
      h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' },
        PORTIONS.map(([size, label]) => h('button', { type: 'button', 'aria-label': PORTION_NAMES[size], onclick: () => choose(size) }, label))),
      h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
    ].filter(Boolean);
  });

  const undo = async (dish) => {
    const waiting = eating(dish);
    if (waiting) {
      if (!await discard(waiting.key)) notice('Zrovna se to zapisuje, zkus to za chvilku.');
      return;
    }
    const entry = dish.entry_id;
    await diary.change(() => api.removeEntry(entry)).catch((problem) => { if (problem.status !== 404) throw problem; });
    eaten.set(entry, null);
    changed(filled(dish.position, null));
  };

  /** The button that writes the dish down, or what became of it. */
  const choice = (dish) => {
    const waiting = eating(dish);
    if (!waiting && !isEaten(dish)) {
      if (questions.isWaiting(shown)) return null;
      return h('button', { type: 'button', class: 'primary', 'data-focus': `eat-${dish.position}`, onclick: () => eat(dish) }, 'Dám si tohle');
    }
    const entry = eaten.get(dish.entry_id);
    const portion = PORTION_NAMES[waiting ? waiting.factor : entry && portionOf(entry).factor];
    const when = entry && !waiting ? said(entry, session().today) : null;
    const text = waiting
      ? { sending: 'Zapisuje se', waiting: waiting.problem ? 'Zapíše se, až bude signál' : 'Zapisuje se', refused: waiting.problem }[waiting.state]
      : ['Zapsáno', when].filter(Boolean).join(' ');
    return h('div', { class: 'written' },
      h('p', { role: 'status' }, icon(waiting ? 'sending' : 'ok'), h('span', {}, h('strong', {}, text), portion && `, ${portion}`)),
      h('span', { class: 'written-actions' },
        waiting?.state === 'refused' && h('button', { type: 'button', class: 'link', onclick: () => tryAgain(waiting.key) }, 'Zkusit znovu'),
        entry && !waiting && h('a', { class: 'button link', href: `#/zaznam/${entry.date}/${entry.id}` }, 'Upravit'),
        h('button', { type: 'button', class: 'link', 'data-focus': `undo-${dish.position}`, onclick: () => undo(dish) }, 'Vrátit')));
  };

  /** What the dish would do to the day; one that is written has done it. */
  const effect = (dish) => {
    const { diet } = shown;
    const done = isEaten(dish);
    // What was written may be only a part of the dish.
    const totals = (done && eaten.get(dish.entry_id)?.totals) || dish.totals;
    const fat = totals.fat_high;
    const after = done ? diet : { ...diet, eaten: diet.eaten + fat, left: Math.max(0, diet.limits.day - diet.eaten - fat) };
    const { over, text, bound } = balance(after);
    const rest = done
      ? (over ? `dnes jsi ${bound}${text} přes limit` : `dnes zbývá ${bound}${text}`)
      : (over ? `pak budeš dnes ${bound}${text} přes limit` : `pak dnes zbude ${bound}${text}`);
    const part = !done && fitting(dish.verdict);
    return [
      impact(after, fat, h('strong', {}, `${fatRange(totals, diet.limits)} tuku`), `${rest}.`),
      part && h('p', { class: 'fitting' }, part),
    ];
  };

  const tip = (dish) => dish.tip && h('p', { class: 'tip' }, h('strong', {}, 'Lehčí varianta: '), tied(dish.tip));
  const consists = (dish) => contents(dish, shown.diet?.limits, dish.typical
    ? 'Obvyklé hodnoty takového jídla, tahle porce může být jiná.'
    : 'Hodnoty jsou odhad.');
  const energy = (dish) => h('p', { class: 'answer-energy' }, h('strong', {}, kcal(dish.totals.kcal)), ` ${fatRange(dish.totals)} tuku`);

  const single = (dish) => [
    dish.verdict ? advice(dish) : energy(dish),
    dish.verdict && effect(dish),
    tip(dish),
    consists(dish),
  ];

  const row = (dish) => {
    const { position, totals, verdict } = dish;
    const detail = h('div', { class: 'dish-detail', id: `dish-${position}`, hidden: !open.has(position) },
      verdict && [reasonOf(verdict) && h('p', {}, reasonOf(verdict)), effect(dish)],
      tip(dish),
      choice(dish),
      consists(dish));
    const button = h('button', {
      type: 'button', class: 'dish-row', 'aria-expanded': String(open.has(position)), 'aria-controls': `dish-${position}`, 'data-focus': `dish-${position}`,
      onclick: () => {
        const opened = !open.delete(position);
        if (opened) open.add(position);
        detail.hidden = !opened;
        button.setAttribute('aria-expanded', String(opened));
      },
    },
    h('span', { class: 'dish-text' },
      h('strong', { class: 'dish-title' }, tied(dish.title)),
      verdict ? shortAdvice(dish) : h('span', { class: 'dish-fat' }, `${fatRange(totals)} tuku`),
      (isEaten(dish) || eating(dish)) && h('span', { class: 'dish-written' }, isEaten(dish) ? 'Zapsáno' : 'Zapisuje se')),
    h('span', { class: 'dish-side' },
      h('strong', {}, verdict ? grams(totals.fat_high, shown.diet.limits.meal) : kcal(totals.kcal), verdict && h('span', { class: 'visually-hidden' }, ' tuku')),
      dish.typical && h('span', {}, 'obvykle')),
    icon('open'));
    return h('li', {}, button, detail);
  };

  const drawTop = () => {
    const waiting = job();
    const at = momentOf(shown ? questions.askedAt(shown) : waiting.created);
    const many = shown?.dishes.length > 1;
    const left = many && shown.diet && balance(shown.diet);
    fill(top,
      waiting ? unsentThumbnail(waiting) : thumbnail(shown),
      h('div', {},
        h('h1', {}, shown ? questionTitle(shown) : brief(waiting.note) || 'Dotaz z fotky'),
        h('p', {}, `${many && shown.diet ? 'Od nejvhodnějšího. ' : ''}Dotaz ${said(at, session().today)}`),
        left && h('p', {}, left.over ? `Dnes jsi ${left.bound}${left.text} tuku přes limit` : `Dnes zbývá ${left.bound}${left.text} tuku`)));
  };

  /** What the person should know before believing the answer. */
  const remarks = () => {
    const { analysis, dishes } = shown;
    const known = dishes.length > 0;
    const at = questions.askedAt(shown);
    return [
      offline && status('missing', 'Bez signálu. Tohle je poslední známý stav.'),
      questions.isWaiting(shown) && status('waiting', known ? 'Zjišťuje se znovu, zatím platí původní odpověď.' : 'Zjišťuje se. Můžeš to zavřít, odpověď najdeš na dnešku.'),
      analysis.state === 'failed' && status('missing', `${known ? 'Nový rozbor se nepovedl, platí původní odpověď.' : 'Bez odpovědi.'} ${analysis.failure.message}`),
      known && shown.diet && Date.now() - at > OLD_MS
        && status('waiting', `Dotaz je z ${clock(momentOf(at).time)}, zbývající tuk se počítá teď.`),
    ];
  };

  /** Not sent yet: nothing is known but why. */
  const drawUnsent = ({ key, state, problem }) => {
    fill(answer,
      status(state === 'refused' ? 'avoid' : 'sending', state === 'sending' ? 'Odesílá se' : (problem ?? 'Čeká na odeslání')),
      state !== 'refused' && h('p', { class: 'hint' }, 'Můžeš to zavřít, odpověď najdeš na dnešku.'),
      state !== 'sending' && h('div', { class: 'actions' },
        h('button', { type: 'button', onclick: () => tryAgain(key) }, state === 'refused' ? 'Zkusit znovu' : 'Odeslat teď'),
        h('button', { type: 'button', class: 'danger', onclick: () => forget(key) }, 'Smazat')));
    fill(bar, back());
  };

  const forget = async (key) => {
    if (!await confirmed('Smazat dotaz?', 'Ještě není na serveru, takže se nedá vrátit.', 'Smazat', 'Nechat')) return;
    if (await discard(key)) location.replace('#/');
  };

  const remove = async () => {
    if (!await confirmed('Smazat dotaz?', `Zmizí${shown.analysis.photo ? ' i s fotkou' : ''}. Co je zapsané v jídelníčku, zůstane.`, 'Smazat', 'Nechat')) return;
    await questions.remove(id);
    location.replace('#/');
    notice('Dotaz je smazaný.');
  };

  const back = (text = 'Zpět na dnešek') => h('a', { class: 'button', href: '#/' }, text);

  /** In the order of the first look, as long as the dishes are the same ones. */
  const dishes = () => {
    if (order.revision !== shown.revision) {
      order = { revision: shown.revision, positions: shown.dishes.map(({ position }) => position) };
    }
    return order.positions.map((position) => shown.dishes.find((dish) => dish.position === position)).filter(Boolean);
  };

  let drawn = '';
  const draw = () => {
    const waiting = job();
    if (!waiting && !shown) return;
    const states = [...unsent('question', 'dish')].map(({ key, state, problem }) => [key, state, problem]);
    const shape = JSON.stringify([shown, offline, states, [...eaten]]);
    if (shape === drawn) return;
    drawn = shape;
    drawTop();
    if (waiting) {
      drawUnsent(waiting);
      return;
    }
    const list = dishes();
    const [only] = list.length === 1 ? list : [];
    fill(answer, remarks(),
      only && single(only),
      list.length > 1 && h('ul', { class: 'dishes' }, list.map(row)));
    const repeatable = analyses.available && !questions.isWaiting(shown) && shown.analysis.photo?.large !== false
      && !shown.dishes.some((dish) => isEaten(dish) || eating(dish));
    again.update(repeatable ? shown.analysis : null);
    fill(end,
      h('a', { class: 'button link', href: '#/dotazy' }, 'Minulé dotazy'),
      h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat dotaz'));
    const next = only && choice(only);
    fill(bar, back(next && !next.matches('.written') ? 'Zpět' : undefined), next);
    if (!questions.isWaiting(shown)) questions.see(id);
  };

  /** Grows with every change made here; what was read before it is not used. */
  let changes = 0;
  const refresh = refreshing(async () => {
    if (id === null) return 'settled';
    const before = changes;
    try {
      const fresh = await questions.load(id);
      for (const { entry_id: entry } of fresh.dishes) {
        if (entry === null || eaten.has(entry)) continue;
        eaten.set(entry, await api.entry(entry).catch((problem) => {
          if (problem.status !== 404) throw problem;
          return null;
        }));
      }
      if (before !== changes) return 'settled';
      shown = fresh;
      offline = false;
    } catch (problem) {
      if (signal.aborted) return 'settled';
      if (problem.status === 404) {
        location.replace('#/dotazy');
        notice('Tenhle dotaz už neexistuje.');
        return 'settled';
      }
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    if (signal.aborted) return 'settled';
    draw();
    if (offline) return 'offline';
    return questions.isWaiting(shown) ? 'waiting' : 'settled';
  }, signal);

  /** Shows a state that the server has just confirmed. */
  const changed = (next) => {
    changes += 1;
    shown = next;
    draw();
    refresh();
  };
  const filled = (position, entry) => ({
    ...shown, dishes: shown.dishes.map((dish) => (dish.position === position ? { ...dish, entry_id: entry } : dish)),
  });

  queue.addEventListener('change', draw, { signal });
  queue.addEventListener('sent', ({ detail: { job: sent, result } }) => {
    if (sent.kind === 'question' && sent.key === name) {
      id = result.id;
      settleAddress();
      changed(result);
    } else if (sent.kind === 'dish' && sent.question.id === id) {
      eaten.set(result.id, result);
      changed(filled(sent.dish.position, result.id));
    }
  }, { signal });

  draw();
  refresh();
  return element;
}
