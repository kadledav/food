// "Nesedlo mi to" on the screen: at a meal one tap marks it and the rest is
// optional, without a meal there is a short sheet.

import { together } from '../amending.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { cancel, fill, h, icon, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { addDays, clock, named, now } from '../format.js';
import { mostFat, status, title as titleOf } from '../parts.js';
import { tryAgain } from '../queue.js';
import { Changed } from '../saved.js';
import { isGoing, JUST_NOW, markMeal, moveToMeal, removeTrouble, rewriteTrouble, strengthName, STRENGTHS, strongOf, TROUBLE, troubleOf, troubleOnWay, troublesOf, unmarkMeal, waitingTroubles } from '../troubles.js';
import { writeTrouble } from '../written.js';
import { callingState, sayWhenToCall, showWhenToCall, whenToCall } from './calling.js';

const NOTE_CHARS = 200;
const HOURS = [0, 1, 2, 3, 4, 6, 12, 24];
/** The server takes "two hours ago" of a meal written a while late. */
const ROUNDED_MS = 30 * 60_000;
const NOT_SAFE = 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se to zapíše.';

const momentMs = ({ date, time }) => new Date(`${date}T${time}`).getTime();
/** When the trouble of a meal came, as far as anybody said. */
const cameAfter = (entry, hours) => momentMs(entry) + (hours ?? 0) * 3_600_000;
const hoursName = (hours) => (hours === 0 ? 'hned' : `${String(hours).replace('.', ',')}\u00a0h`);

/** One of a few, where a second tap takes the choice back. */
const chips = (title, name, options, chosen, choose) => h('div', { class: 'part' },
  h('h3', { id: `feeling-${name}` }, title),
  h('div', { class: 'choices', role: 'group', 'aria-labelledby': `feeling-${name}` },
    options.map(([value, label]) => h('button', {
      type: 'button', class: 'chip', 'aria-pressed': String(value === chosen), 'data-focus': `feeling-${name}-${value}`, onclick: () => choose(value === chosen ? null : value),
    }, label))));

const noteField = (value) => h('textarea', { id: 'feeling-note', rows: 2, maxlength: NOTE_CHARS, enterkeyhint: 'done' }, value);
const askNote = (value, save) => sheet('Poznámka k potížím', (close) => {
  const note = noteField(value);
  note.setAttribute('autofocus', '');
  return [
    form({ button: 'Uložit', onsubmit: async () => { close(); await save(note.value.trim()); } }, field('Jak to bylo', note, 'Nepovinná. Uvidíš ji ty a zpráva pro lékaře.')),
    cancel(close),
  ];
});

/** The part of the screen of a meal. Returns {element, update}; `update` takes the entry. */
export function feeling() {
  const element = h('div', {});
  let shown = null;
  let drawn = '';

  const say = async (changes) => { if (!await markMeal(shown, changes)) notice(NOT_SAFE); };
  const marked = ({ strength, hours, note, written }, way) => {
    const came = cameAfter(shown, hours);
    // What is yet to come cannot be said.
    const passed = Date.now() - momentMs(shown) + ROUNDED_MS;
    const known = hours === null || HOURS.includes(hours) ? HOURS : [...HOURS, hours].sort((a, b) => a - b);
    const possible = known.filter((one) => one === hours || one * 3_600_000 <= passed);
    const call = whenToCall({ strength, came, written });
    const onWay = way && [
      status(way.state === 'refused' ? 'avoid' : 'sending', way.problem ?? 'Odesílá se dlouho, asi je slabý signál'),
      // A refused one is put right by what is under it.
      way.state !== 'refused' && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: () => tryAgain(way.key) }, 'Zkusit znovu')),
    ];
    return h('section', { class: 'upset' },
      h('div', { class: 'heading' }, h('h2', {}, 'Nesedlo mi to'), h('button', { type: 'button', class: 'link', 'data-focus': 'unmark', onclick: () => unmarkMeal(shown) }, 'Vrátit')),
      !call && onWay,
      chips('Jak moc', 'strength', STRENGTHS, strength, async (value) => {
        sayWhenToCall({ strength: value, came, written: JUST_NOW });
        await say({ strength: value });
        showWhenToCall(element);
      }),
      call,
      // Whom to call is more than whether it was sent.
      call && onWay,
      chips('Za jak dlouho po jídle', 'hours', possible.map((one) => [one, hoursName(one)]), hours, (value) => say({ hours: value })),
      note && h('p', { class: 'feeling-note' }, note),
      h('p', {}, h('button', { type: 'button', class: 'link', 'data-focus': 'feeling-note', onclick: () => askNote(note, (text) => say({ note: text })) }, note ? 'Upravit popis potíží' : 'Popsat potíže')),
      h('p', { class: 'hint' }, 'Nic z toho není povinné. Přehled časem ukáže, jestli se něco opakuje.'));
  };

  const update = (entry) => {
    shown = entry;
    const trouble = troubleOf(entry);
    const way = troubleOnWay(entry);
    const started = momentMs(entry) <= Date.now();
    // The hours to choose from grow with the time.
    const shape = JSON.stringify([trouble, way, started, entry.date, entry.time, trouble && Math.floor(Date.now() / ROUNDED_MS)]);
    if (shape === drawn) return;
    drawn = shape;
    fill(element, trouble ? marked(trouble, way)
      : started && h('p', {}, h('button', { type: 'button', 'data-focus': 'unmark', onclick: () => say({}) }, 'Nesedlo mi to')),
    !trouble && way && status('sending', 'Vrátí se, až bude signál.'));
  };
  return { element, update };
}

/** "dost, po 2 h" and the note; empty when nothing was said. */
export const troubleWords = ({ strength, hours, note }) => [
  strengthName(strength), hours !== null && (hours === 0 ? 'hned po jídle' : `po\u00a0${hoursName(hours)}`), note,
].filter(Boolean).join(', ');

const DAY_MS = 24 * 3_600_000;
/** Those of the day before only so far; what was eaten on the same day may be it any time. */
const OFFERED = 3;
/** How long the sheet may wait for yesterday, only just after midnight. */
const PATIENCE_MS = 1500;

/** All meals of the day and the last ones eaten before `moment`; without its time those of the end of the day. */
function mealsBefore({ date, time }) {
  const until = momentMs({ date, time: time || '23:59' });
  return [addDays(date, -1), date].flatMap((day) => diary.knownDay(day)?.entries ?? [])
    .filter((entry) => momentMs(entry) <= until && until - momentMs(entry) < DAY_MS)
    .sort((a, b) => momentMs(b) - momentMs(a)).filter((entry, index) => index < OFFERED || entry.date === date);
}
/** After midnight what it may be from was eaten on the day before, and that may not be here yet. */
const lookBack = async ({ date, time }, today) => {
  const before = addDays(date, -1);
  if (diary.knownDay(before) || mealsBefore({ date, time }).length > 1) return;
  await Promise.race([diary.loadDay(before, today).catch(() => {}), new Promise((resolve) => { setTimeout(resolve, PATIENCE_MS); })]);
};

/** Whole hours and halves that have passed. */
const hoursAfter = (entry, moment) => Math.max(0, Math.floor((momentMs(moment) - momentMs(entry)) / 1_800_000) / 2);

/**
 * What the person says that it was after. `moment` tells when it was. The choice
 * stays also while the time is being changed and does not fit it.
 */
function cause(moment) {
  /** Undefined until something is chosen, null for "I do not know", which means the same. */
  let chosen;
  const known = () => (moment().date ? mealsBefore(moment()) : []);
  const meal = () => (chosen ? known().find(({ id }) => id === chosen.id) : undefined);
  const misfit = () => (chosen && !meal() ? `Jídlo ${named(titleOf(chosen))} k\u00a0tomuhle času nepatří. Oprav čas, nebo vyber něco jiného.` : null);
  return {
    /** Is there anything to choose from, or a choice to take back? */
    isOffered: () => known().length > 0 || Boolean(chosen),
    /** The chosen one, if there is any that fits. */
    meal,
    /** The same for storing it: what was chosen is never left out without a word. */
    agreed: () => {
      if (misfit()) throw new api.ApiError(misfit(), 422);
      return meal();
    },
    view: (date, redraw) => [
      fromWhat(known(), chosen && !meal() ? undefined : chosen && chosen.id, date, (value) => { chosen = value; redraw(); }),
      misfit() && h('p', { class: 'hint', role: 'status' }, misfit()),
    ],
  };
}

/** The choice of what it was after: `known` meals and that nobody knows. `chosen` is the number of one, null or undefined, as in `cause`. */
function fromWhat(known, chosen, date, choose) {
  const { date: today } = now();
  const row = (entry, title, more) => h('button', { type: 'button', 'aria-pressed': String(chosen === (entry && entry.id)), 'data-focus': `from-${entry && entry.id}`, onclick: () => choose(entry) },
    h('strong', {}, title), more && h('span', {}, more));
  return h('div', { class: 'part' }, h('h3', { id: 'feeling-from' }, 'Po čem, když to víš'),
    h('div', { class: 'choices from', role: 'group', 'aria-labelledby': 'feeling-from' },
      known.map((entry) => row(entry, titleOf(entry), [`${entry.date === today || entry.date === date ? '' : 'včera '}${clock(entry.time)}`, entry.items.length > 0 && `${mostFat(entry.totals)} tuku`].filter(Boolean).join(', '))),
      row(null, 'Nevím, nebo něco jiného')));
}

/**
 * What came after which meal, with nothing chosen before. It belongs to that
 * meal then; what is from something else, or from what nobody has said, has
 * only its time. The meal can be added later in `askTrouble`.
 */
export async function askFeeling(date) {
  const { date: today } = now();
  const isToday = date === today;
  await lookBack(isToday ? now() : { date, time: '' }, today);
  let strength = null;
  const day = h('input', { type: 'date', id: 'trouble-date', value: date, required: true, min: '2000-01-01', max: today });
  const time = h('input', { type: 'time', id: 'trouble-time' });
  const note = noteField('');
  const meals = h('div', {});
  const levels = h('div', { class: 'part' });
  const when = h('div', {});
  /** It is now, until the person says another time. */
  let isNow = isToday;
  const moment = () => (isNow ? now() : { date: day.value, time: time.value.slice(0, 5) });
  const from = cause(moment);
  /** What is just being said; without a time it is as old as its meal, else the end of the day. */
  const about = () => {
    const at = moment();
    const meal = at.time ? undefined : from.meal();
    return { strength, written: JUST_NOW, came: momentMs(meal ?? { date: at.date, time: at.time || '23:59' }) };
  };
  const draw = () => {
    fill(meals, from.view(date, draw));
    fill(levels, chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { strength = value; sayWhenToCall(about()); draw(); showWhenToCall(levels); }), whenToCall(about()));
  };
  const drawWhen = () => fill(when, isNow
    ? h('p', { class: 'capture-when' }, h('span', {}, `Teď, ${clock(now().time)}`), h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: () => { time.value = now().time; isNow = false; drawWhen(); } }, 'Změnit čas'))
    : h('div', { class: 'pair' }, field('Kdy', day), field('Čas', time)));
  [day, time].forEach((input) => input.addEventListener('change', draw));
  draw();
  drawWhen();
  await sheet('Není mi po jídle dobře', (close) => [
    form({ button: 'Zapsat', onsubmit: async () => {
      const at = moment();
      const meal = from.agreed();
      if (!at.time && !meal) throw new api.ApiError('Napiš, v\u00a0kolik to bylo.', 422);
      if (at.time && momentMs(at) > Date.now() + 60_000) throw new api.ApiError('Tenhle čas ještě nebyl.', 422);
      const words = note.value.trim();
      const isSafe = meal
        // What was said about the meal before stays, unless it is said again.
        ? await markMeal(meal, { ...(at.time && { hours: hoursAfter(meal, at) }), ...(strength !== null && { strength }), ...(words && { note: words }) })
        : await writeTrouble({ strength, note: words }, at);
      close();
      if (!isSafe) notice(NOT_SAFE);
      else if (meal) notice(`Zapsáno k\u00a0jídlu ${named(titleOf(meal))}.`);
    } }, meals, levels, when, field('Poznámka, když je potřeba', note)),
    cancel(close),
  ]);
}

/** Resolves to true when something changed. `stored` is one of the server to change, else `refused` is a job that it did not take. */
export async function askTrouble(stored, refused = null) {
  let changed = false;
  const before = stored ?? { ...refused.about, ...refused.moment };
  let { strength } = before;
  /** Whatever the time of the trouble is, who taps now needs to know now. */
  let written = stored ? stored.written : JUST_NOW;
  const today = now().date;
  const day = h('input', { type: 'date', id: 'trouble-date', value: before.date, required: true, min: '2000-01-01', max: today });
  const time = h('input', { type: 'time', id: 'trouble-time', value: before.time, required: true });
  const note = noteField(before.note);
  const levels = h('div', { class: 'part' });
  const meals = h('div', {});
  const moment = () => ({ date: day.value, time: time.value.slice(0, 5) });
  /** The meal that it is given to only now. */
  const from = cause(moment);
  const drawMeals = () => fill(meals, stored && from.isOffered() && from.view(day.value, drawMeals));
  const about = () => ({ strength, written, came: momentMs({ date: day.value, time: time.value || '23:59' }) });
  const draw = () => fill(levels, chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { strength = value; written = JUST_NOW; sayWhenToCall(about()); draw(); showWhenToCall(levels); }), whenToCall(about()));
  [day, time].forEach((input) => input.addEventListener('change', () => { draw(); drawMeals(); }));
  draw();
  drawMeals();
  await sheet('Upravit potíže', (close) => {
    const save = async () => {
      const at = moment();
      if (momentMs(at) > Date.now() + 60_000) throw new api.ApiError('Tenhle čas ještě nebyl.', 422);
      const about = { strength, note: note.value.trim() };
      const meal = from.agreed();
      if (stored && meal) {
        const its = { ...about, hours: hoursAfter(meal, at) };
        const known = troubleOf(meal);
        if (known && together(known, its).note.length > NOTE_CHARS) throw new api.ApiError('U\u00a0jídla už jedna poznámka je a\u00a0obě dohromady jsou moc dlouhé. Zkrať tuhle.', 422);
        if (!await moveToMeal(meal, stored, its)) throw new api.ApiError(NOT_SAFE, 507);
        notice(`Zapsáno k\u00a0jídlu ${named(titleOf(meal))}.`);
      } else if (stored) {
        try {
          diary.addTrouble(await diary.change(() => rewriteTrouble(stored, { ...at, ...about, hours: null })));
        } catch (problem) {
          if (problem instanceof Changed) stored = problem.stored;
          throw problem;
        }
      } else if (!await writeTrouble(about, at, refused)) notice(NOT_SAFE);
      changed = true;
      close();
    };
    return [
      form({ button: stored ? 'Uložit' : 'Zapsat', onsubmit: save },
        meals, levels, h('div', { class: 'pair' }, field('Kdy', day), field('Čas', time)), field('Poznámka, když je potřeba', note)),
      stored && h('button', { type: 'button', class: 'danger', onclick: async () => { await removeTrouble(stored); changed = true; close(); } }, 'Smazat'),
      cancel(close),
    ].filter(Boolean);
  });
  return changed;
}

/** Of a day that this phone knows. */
const knownTroubles = (day) => (day ? [
  ...day.entries.filter(({ id }) => !isGoing(id)).map((entry) => ({ entry, trouble: troubleOf(entry) })).filter(({ trouble }) => trouble)
    .map(({ entry, trouble }) => ({ ...trouble, came: cameAfter(entry, trouble.hours) })),
  ...troublesOf(day).map((trouble) => ({ ...trouble, came: momentMs(trouble) })),
] : []);

/**
 * What the day says about when not to wait, once for all of it, as `callingState`;
 * `day` may not be known. Today says it also of what began on the days before.
 */
export function callOnDay(date, day, today) {
  const waiting = waitingTroubles().map((trouble) => ({ ...trouble, came: cameAfter(trouble, trouble.hours) }));
  const strong = (one) => (one ? strongOf(one) : []).map((trouble) => ({ ...trouble, came: momentMs(trouble) }));
  let all = [...waiting.filter((trouble) => trouble.date === date), ...knownTroubles(day)];
  if (date === today) {
    // Today has them from the server. After midnight without a signal it is not here yet, only the days before are.
    const known = day ? [] : [1, 2, 3, 4, 5, 6, 7].map((count) => diary.knownDay(addDays(today, -count)));
    all = [...all, ...waiting, ...strong(day), ...known.flatMap((one) => [...knownTroubles(one), ...strong(one)])];
  }
  return callingState(all);
}

/** A trouble without a meal in the list of its day; `changed` is called when it was edited. */
export const troubleRow = (trouble, changed) => h('li', {}, h('button', {
  type: 'button', class: 'meal', 'data-focus': `trouble-${trouble.id}`,
  onclick: async () => { if (await askTrouble(trouble)) changed(); },
},
h('span', { class: 'thumbnail' }, icon('feeling')),
h('span', { class: 'meal-text' }, h('strong', { class: 'meal-title' }, TROUBLE), troubleWords(trouble) && h('span', {}, troubleWords(trouble))),
h('span', { class: 'meal-side' }, h('time', {}, clock(trouble.time)))));
