// "Nesedlo mi to" on the screen: at a meal one tap marks it and the rest is
// optional, without a meal there is a short sheet.

import * as api from '../api.js';
import * as diary from '../diary.js';
import { fill, h, icon, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { addDays, clock, named, now } from '../format.js';
import { mostFat, status, title as titleOf } from '../parts.js';
import { tryAgain } from '../queue.js';
import { Changed } from '../saved.js';
import { markMeal, removeTrouble, rewriteTrouble, strengthName, STRENGTHS, TROUBLE, troubleOf, troubleOnWay, unmarkMeal } from '../troubles.js';
import { writeTrouble } from '../written.js';

const NOTE_CHARS = 200;
const HOURS = [0, 1, 2, 3, 4, 6, 12, 24];
/** The server takes "two hours ago" of a meal written a while late. */
const ROUNDED_MS = 30 * 60_000;
const NOT_SAFE = 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se to zapíše.';

const momentMs = ({ date, time }) => new Date(`${date}T${time}`).getTime();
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
    h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
  ];
});

/** The part of the screen of a meal. Returns {element, update}; `update` takes the entry. */
export function feeling() {
  const element = h('div', {});
  let shown = null;
  let drawn = '';

  const say = async (changes) => { if (!await markMeal(shown, changes)) notice(NOT_SAFE); };
  const marked = ({ strength, hours, note }, way) => {
    // What is yet to come cannot be said.
    const passed = Date.now() - momentMs(shown) + ROUNDED_MS;
    const known = hours === null || HOURS.includes(hours) ? HOURS : [...HOURS, hours].sort((a, b) => a - b);
    const possible = known.filter((one) => one === hours || one * 3_600_000 <= passed);
    return h('section', { class: 'upset' },
      h('div', { class: 'heading' }, h('h2', {}, 'Nesedlo mi to'), h('button', { type: 'button', class: 'link', 'data-focus': 'unmark', onclick: () => unmarkMeal(shown) }, 'Vrátit')),
      way && [
        status(way.state === 'refused' ? 'avoid' : 'sending', way.problem ?? 'Odesílá se dlouho, asi je slabý signál'),
        // A refused one is put right by what is under it.
        way.state !== 'refused' && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: () => tryAgain(way.key) }, 'Zkusit znovu')),
      ],
      chips('Jak moc', 'strength', STRENGTHS, strength, (value) => say({ strength: value })),
      chips('Za jak dlouho po jídle', 'hours', possible.map((one) => [one, hoursName(one)]), hours, (value) => say({ hours: value })),
      note && h('p', { class: 'feeling-note' }, note),
      h('p', {}, h('button', { type: 'button', class: 'link', 'data-focus': 'feeling-note', onclick: () => askNote(note, (text) => say({ note: text })) }, note ? 'Upravit poznámku' : 'Přidat poznámku')),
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
/** More would push the rest of the sheet away. */
const OFFERED = 3;
/** How long the sheet may wait for yesterday, only just after midnight. */
const PATIENCE_MS = 1500;

/** The last meals eaten before `moment`; without its time those of the end of the day. */
function mealsBefore({ date, time }) {
  const until = momentMs({ date, time: time || '23:59' });
  return [addDays(date, -1), date].flatMap((day) => diary.knownDay(day)?.entries ?? [])
    .filter((entry) => momentMs(entry) <= until && until - momentMs(entry) < DAY_MS)
    .sort((a, b) => momentMs(b) - momentMs(a)).slice(0, OFFERED);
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
 * What came after which meal, with nothing chosen before. It belongs to that
 * meal then; what is from something else has only its time.
 */
export async function askFeeling(date) {
  const { date: today } = now();
  const isToday = date === today;
  await lookBack(isToday ? now() : { date, time: '' }, today);
  /** Undefined until something is chosen, null for "I do not know". */
  let from;
  let strength = null;
  const day = h('input', { type: 'date', id: 'trouble-date', value: date, required: true, min: '2000-01-01', max: today });
  const time = h('input', { type: 'time', id: 'trouble-time' });
  const note = noteField('');
  const meals = h('div', {});
  const levels = h('div', {});
  const when = h('div', {});
  /** It is now, until the person says another time. */
  let isNow = isToday;
  const moment = () => (isNow ? now() : { date: day.value, time: time.value.slice(0, 5) });
  const row = (value, title, about) => h('button', { type: 'button', 'aria-pressed': String(from === value), 'data-focus': `from-${value}`, onclick: () => { from = value; draw(); } },
    h('strong', {}, title), about && h('span', {}, about));
  const draw = () => {
    const known = day.value ? mealsBefore(moment()) : [];
    // One that is not before the trouble any more cannot be the cause.
    if (from != null && !known.some(({ id }) => id === from)) from = undefined;
    fill(meals, h('div', { class: 'part' }, h('h3', { id: 'feeling-from' }, 'Po čem'),
      h('div', { class: 'choices from', role: 'group', 'aria-labelledby': 'feeling-from' },
        known.map((entry) => row(entry.id, titleOf(entry), [`${entry.date === today || entry.date === date ? '' : 'včera '}${clock(entry.time)}`, entry.items.length > 0 && `${mostFat(entry.totals)} tuku`].filter(Boolean).join(', '))),
        row(null, 'Nevím, nebo něco jiného'))));
    fill(levels, chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { strength = value; draw(); }));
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
      const meal = mealsBefore(at).find(({ id }) => id === from);
      if (from === undefined) throw new api.ApiError('Vyber, po čem to bylo, nebo že nevíš.', 422);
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
    h('button', { type: 'button', onclick: close }, 'Zavřít'),
  ]);
}

/** Resolves to true when something changed. `stored` is one of the server to change, else `refused` is a job that it did not take. */
export async function askTrouble(stored, refused = null) {
  let changed = false;
  const before = stored ?? { ...refused.about, ...refused.moment };
  let { strength } = before;
  const today = now().date;
  const day = h('input', { type: 'date', id: 'trouble-date', value: before.date, required: true, min: '2000-01-01', max: today });
  const time = h('input', { type: 'time', id: 'trouble-time', value: before.time, required: true });
  const note = noteField(before.note);
  const levels = h('div', {});
  const draw = () => fill(levels, chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { strength = value; draw(); }));
  draw();
  await sheet('Upravit potíže', (close) => {
    const save = async () => {
      const moment = { date: day.value, time: time.value.slice(0, 5) };
      if (momentMs(moment) > Date.now() + 60_000) throw new api.ApiError('Tenhle čas ještě nebyl.', 422);
      const about = { strength, note: note.value.trim() };
      if (stored) {
        try {
          await diary.change(() => rewriteTrouble(stored, { ...moment, ...about, hours: null }));
        } catch (problem) {
          if (problem instanceof Changed) stored = problem.stored;
          throw problem;
        }
      } else if (!await writeTrouble(about, moment, refused)) notice(NOT_SAFE);
      changed = true;
      close();
    };
    return [
      form({ button: stored ? 'Uložit' : 'Zapsat', onsubmit: save },
        levels, h('div', { class: 'pair' }, field('Kdy', day), field('Čas', time)), field('Poznámka, když je potřeba', note)),
      stored && h('button', { type: 'button', class: 'danger', onclick: async () => { await removeTrouble(stored); changed = true; close(); } }, 'Smazat'),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ].filter(Boolean);
  });
  return changed;
}

/** A trouble without a meal in the list of its day; `changed` is called when it was edited. */
export const troubleRow = (trouble, changed) => h('li', {}, h('button', {
  type: 'button', class: 'meal', 'data-focus': `trouble-${trouble.id}`,
  onclick: async () => { if (await askTrouble(trouble)) changed(); },
},
h('span', { class: 'thumbnail' }, icon('feeling')),
h('span', { class: 'meal-text' }, h('strong', { class: 'meal-title' }, TROUBLE), troubleWords(trouble) && h('span', {}, troubleWords(trouble))),
h('span', { class: 'meal-side' }, h('time', {}, clock(trouble.time)))));
