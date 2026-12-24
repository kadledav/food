// The home screen: what is left of the day, the last days, the meals.

import { ApiError } from '../api.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, icon, keeper } from '../dom.js';
import { addDays, clock, dayName, dayOfMonth, grams, gramsOf, kcal, longDay, mealName, momentOf, plural, shortWeekday } from '../format.js';
import { balance, butter, questionTitle, status, thumbnail, title } from '../parts.js';
import * as questions from '../questions.js';
import { discard, queue, tryAgain, unsent } from '../queue.js';
import { refreshing } from '../refresh.js';
import { unsentThumbnail } from '../unsent.js';
import { shortVerdict } from '../verdict.js';
import { capturing, continueDraft } from './capturing.js';

/** `session` returns the present one; `signal` ends when the screen goes away. */
export function day({ date, session, signal }) {
  const { today, analyses } = session();
  let shown = diary.knownDay(date);
  /** Why the shown state is not fresh, if it is not. */
  let problem = null;

  const top = h('header', { class: 'day-top' });
  const strip = h('nav', { class: 'strip', 'aria-label': 'Poslední dny' });
  const list = h('div', { class: 'meals' });
  const element = h('div', { class: 'day' }, top, strip, list, analyses.available ? capturing(date, today) : h('p', { class: 'empty' }, 'Rozbor není na serveru zapnutý, nové jídlo teď zapsat nejde.'));

  const queued = () => unsent('meal', 'dish').filter((job) => job.moment.date === date || date === today);
  /** Questions without an answer and with one that was not looked at yet. */
  const asked = () => (date === today ? [...unsent('question'), ...questions.unseen()] : []);
  const queuedRows = keeper((meal) => meal.key, (meal) => queuedRow(meal, today));
  const entryRows = keeper(({ entry }) => entry.id, entryRow);

  let drawn = '';
  /** Leaves the screen alone when nothing changed: a tap may be just happening. */
  const draw = () => {
    const waiting = queued();
    const shape = JSON.stringify([shown, problem, diary.lastDays(today), [...waiting, ...asked()].map(({ key, state, problem: why, id, analysis }) => [key, state, why, id, analysis])]);
    if (shape === drawn) return;
    drawn = shape;
    fill(top,
      h('div', { class: 'day-title' },
        h('h1', {}, dayName(date, today), date >= addDays(today, -1) && h('small', {}, longDay(date))),
        date !== today && h('a', { class: 'button', href: '#/' }, 'Dnes'),
        h('a', { class: 'icon-button', href: '#/nastaveni', 'aria-label': 'Nastavení' }, icon('settings'))),
      problem && h('p', { class: 'stale', role: 'status' }, icon('missing'), h('span', {}, shown ? `${problem} Tohle je poslední známý stav.` : problem)),
      shown && summary(shown, waiting.filter((job) => job.moment.date === date).length, date === today));
    drawStrip();
    const rows = queuedRows(waiting.map(({ key, state, note, dish, problem: why, moment }) => ({ key, state, name: dish?.title ?? note, problem: why, moment })).reverse());
    const open = asked().map(askedRow);
    fill(list,
      open.length > 0 && h('section', {}, h('h2', {}, 'Můžu tohle?'), h('ul', {}, open)),
      rows.length > 0 && h('section', {}, h('h2', {}, 'Čeká na odeslání'), h('ul', {}, rows)),
      shown && groups(shown, entryRows([...shown.entries].reverse().map((entry) => ({ entry, limits: shown.diet?.limits ?? null })))),
      shown && shown.entries.length === 0 && rows.length === 0 && h('p', { class: 'empty' }, date === today ? 'Dnes ještě nic zapsaného.' : 'Ten den není nic zapsané.'));
  };

  const drawStrip = () => {
    const first = strip.childElementCount === 0;
    const from = strip.scrollLeft;
    fill(strip, diary.lastDays(today).map((one) => stripDay(one, date, today)));
    if (first) requestAnimationFrame(() => {
      const current = strip.querySelector('[aria-current]') ?? strip.lastElementChild;
      strip.scrollLeft = current.offsetLeft - strip.clientWidth + 2 * current.offsetWidth;
      if (date === today) strip.scrollLeft = strip.scrollWidth;
    });
    else strip.scrollLeft = from;
  };

  const load = async () => {
    try {
      [shown] = await Promise.all([diary.loadDay(date, today), diary.loadLastDays(today), date === today && questions.loadUnseen()]);
      problem = null;
    } catch (error) {
      if (!(error instanceof ApiError) || !error.passing) throw error;
      problem = error.unreachable ? 'Bez signálu.' : error.message;
    }
    if (!signal.aborted) draw();
    if (problem) return 'offline';
    return shown.entries.some(diary.isWaiting) || (date === today && questions.unseen().some(questions.isWaiting)) ? 'waiting' : 'settled';
  };
  const refresh = refreshing(load, signal);

  queue.addEventListener('change', draw, { signal });
  queue.addEventListener('sent', ({ detail: { job, result } }) => {
    if (job.kind !== 'question') diary.add(result);
    shown = diary.knownDay(date);
    draw();
    refresh();
  }, { signal });

  draw();
  refresh();
  if (analyses.available) continueDraft(today);
  return element;
}

function summary(day, unsentHere, isToday) {
  const unknown = day.missing + unsentHere;
  const incomplete = unknown > 0 && h('p', { class: 'incomplete' }, icon('missing'), h('span', {}, unknown === 1
    ? 'V součtu chybí jedno jídlo, ještě nemá hodnoty.'
    : `V součtu chybí ${plural(unknown, '', 'jídla', 'jídel')}, ještě nemají hodnoty.`));
  return [day.diet ? fatLeft(day.diet, unknown > 0, isToday) : energyFirst(day), incomplete, values(day)];
}

/** What matters the most, readable at arm's length. */
function fatLeft(diet, incomplete, isToday) {
  const { over, amount, text } = balance(diet);
  // "do 1 g" is a bound already.
  const exact = amount >= 1;
  const label = over
    ? `${isToday ? 'Dnes přes limit' : 'Přes limit'}${exact ? ' o' : ''}`
    : `${isToday ? 'Zbývá' : 'Zbývalo'}${incomplete && exact ? ' nejvýš' : ''}`;
  return h('div', { class: `left ${over ? 'over' : ''}` },
    h('p', { class: 'left-amount' },
      h('span', { class: 'left-label' }, over && icon('avoid'), label),
      ' ',
      h('strong', {}, text.replace(/\D+$/, ''), h('span', {}, '\u00a0g tuku'))),
    butter(diet),
    h('p', { class: 'left-eaten' }, `Snědeno ${gramsOf(diet.eaten, diet.limits.day)}`));
}

function energyFirst({ totals, target }) {
  return h('div', { class: 'left' },
    h('p', { class: 'left-amount' },
      h('span', { class: 'left-label' }, 'Snědeno'),
      ' ',
      h('strong', {}, kcal(totals.kcal).replace(/\D+$/, ''), h('span', {}, '\u00a0kcal'))),
    target && h('p', { class: 'left-eaten' }, `Cíl je ${kcal(target.kcal)}`));
}

function values({ totals, target, diet }) {
  const one = (label, name, write) => h('div', {},
    h('dt', {}, label),
    h('dd', {}, write(totals[name]), target && h('small', {}, `z ${write(target[name])}`)));
  return h('dl', { class: 'values' },
    diet ? one('Energie', 'kcal', kcal) : one('Tuky', 'fat', grams),
    one('Bílkoviny', 'protein', grams),
    one('Sacharidy', 'carbs', grams),
    one('Vláknina', 'fiber', grams));
}

function stripDay({ date, eaten, limit, missing }, shown, today) {
  const over = limit !== null && eaten > limit;
  const bar = h('span', { class: 'strip-bar' }, eaten !== null && h('i'));
  if (eaten !== null && limit !== null) bar.firstChild.style.height = `${Math.min(100, (eaten / limit) * 75)}%`;
  const said = eaten === null ? 'bez záznamu' : limit === null ? 'se záznamem'
    : `${gramsOf(eaten, limit)} tuku${over ? ', přes limit' : ''}${missing ? ', něco chybí' : ''}`;
  return h('a', {
    href: date === today ? '#/' : `#/den/${date}`,
    class: `${over ? 'over' : ''} ${limit === null ? 'plain' : ''}`,
    'aria-current': date === shown && 'date',
    'aria-label': `${dayName(date, today)}, ${said}`,
    'data-focus': date,
  },
  h('span', { class: 'strip-weekday' }, date === today ? 'dnes' : shortWeekday(date)),
  bar,
  h('span', { class: 'strip-number' }, dayOfMonth(date), missing > 0 && '?'));
}

/** The latest meal is the first one, right under the thumb after taking a photo. */
function groups(day, rows) {
  const entries = [...day.entries].reverse();
  const order = [...new Set(entries.map((entry) => entry.meal))];
  return order.map((meal) => {
    const inside = entries.filter((entry) => entry.meal === meal);
    // Not there yet for a meal that was added a moment ago.
    const sum = day.meals.find((one) => one.meal === meal);
    const over = day.diet && sum && sum.fat_high > day.diet.limits.meal;
    return h('section', {},
      h('h2', {}, mealName(meal),
        sum && sum.missing < inside.length && day.diet && h('small', { class: over ? 'over' : '' },
          `${sum.missing > 0 ? 'zatím ' : ''}${gramsOf(sum.fat_high, day.diet.limits.meal)} tuku`)),
      h('ul', {}, entries.map((entry, index) => entry.meal === meal && rows[index])));
  });
}

/** The number at the side is what the day is about: fat, or energy without the diet. */
function entryRow({ entry, limits }) {
  const { analysis } = entry;
  const waiting = diary.isWaiting(entry);
  const known = entry.items.length > 0;
  return h('li', {}, h('a', { class: 'meal', href: `#/zaznam/${entry.date}/${entry.id}`, 'data-focus': `entry-${entry.id}` },
    thumbnail(entry),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, title(entry)),
      waiting && status('waiting', known ? 'Počítá se znovu' : 'Čeká se na hodnoty'),
      analysis?.state === 'failed' && status('missing', known ? 'Nový rozbor se nepovedl' : `Bez hodnot. ${analysis.failure.message}`),
      !waiting && entry.verdict && shortVerdict(entry),
      analysis?.question && !waiting && h('span', { class: 'meal-question' }, 'Jedna otázka na upřesnění')),
    h('span', { class: 'meal-side' },
      h('strong', {}, known ? (limits ? grams(entry.totals.fat_high, limits.meal) : kcal(entry.totals.kcal)) : '?',
        (limits || !known) && h('span', { class: 'visually-hidden' }, known ? ' tuku' : ' hodnoty chybí')),
      h('time', {}, clock(entry.time)))));
}

/** A meal that the server does not have yet. */
function queuedRow({ key, state, name, problem, moment }, today) {
  const remove = async () => {
    if (await confirmed('Smazat jídlo?', 'Ještě není na serveru, takže se nedá vrátit.', 'Smazat', 'Nechat')) await discard(key);
  };
  return h('li', { class: 'meal queued' },
    unsentThumbnail(unsent('meal', 'dish').find((job) => job.key === key)),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, name || 'Jídlo z fotky'),
      state === 'refused' ? status('avoid', problem) : status('sending', state === 'sending' ? 'Odesílá se' : (problem ?? 'Čeká na odeslání')),
      state !== 'sending' && (problem || state === 'refused') && h('span', { class: 'actions' },
        h('button', { type: 'button', onclick: () => tryAgain(key) }, state === 'refused' ? 'Zkusit znovu' : 'Odeslat teď'),
        h('button', { type: 'button', class: 'link', onclick: remove }, 'Smazat'))),
    h('span', { class: 'meal-side' },
      h('time', {}, clock(moment.time)),
      moment.date !== today && h('span', {}, `${dayOfMonth(moment.date)}.`)));
}

/** A question of this phone: a job of the queue, or what the server knows about it. */
function askedRow({ id, key, state, problem, note, small, analysis, dishes, created }) {
  const sent = id !== undefined;
  const { time } = momentOf(sent ? questions.askedAt({ id, created }) : created);
  return h('li', {}, h('a', { class: 'meal', href: `#/dotaz/${id ?? key}`, 'data-focus': `question-${id ?? key}` },
    sent ? thumbnail({ analysis }) : unsentThumbnail({ key, small }),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, sent ? questionTitle({ analysis, dishes }) : note || 'Dotaz z fotky'),
      !sent && status(state === 'refused' ? 'avoid' : 'sending', state === 'sending' ? 'Odesílá se' : (problem ?? 'Čeká na odeslání')),
      sent && questions.isWaiting({ analysis }) && status('waiting', 'Zjišťuje se'),
      sent && analysis.state === 'failed' && status('missing', 'Nepovedlo se'),
      sent && analysis.state === 'done' && h('span', { class: 'meal-question' }, 'Odpověď je tady')),
    h('span', { class: 'meal-side' }, h('time', {}, clock(time)))));
}
