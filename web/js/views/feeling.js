// "Nesedlo mi to" on the screen: at a meal one tap marks it and the rest is
// optional, without a meal there is a short sheet.

import * as api from '../api.js';
import * as diary from '../diary.js';
import { fill, h, icon, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { addDays, clock, now } from '../format.js';
import { status } from '../parts.js';
import { tryAgain } from '../queue.js';
import { Changed } from '../saved.js';
import { isGoing, JUST_NOW, markMeal, removeTrouble, rewriteTrouble, strengthName, STRENGTHS, strongOf, TROUBLE, troubleOf, troubleOnWay, troublesOf, unmarkMeal, waitingTroubles } from '../troubles.js';
import { writeTrouble } from '../written.js';
import { isUrgent, sayWhenToCall, whenToCall } from './calling.js';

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
    h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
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
    return h('section', { class: 'upset' },
      h('div', { class: 'heading' }, h('h2', {}, 'Nesedlo mi to'), h('button', { type: 'button', class: 'link', 'data-focus': 'unmark', onclick: () => unmarkMeal(shown) }, 'Vrátit')),
      way && [
        status(way.state === 'refused' ? 'avoid' : 'sending', way.problem ?? 'Odesílá se dlouho, asi je slabý signál'),
        // A refused one is put right by what is under it.
        way.state !== 'refused' && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: () => tryAgain(way.key) }, 'Zkusit znovu')),
      ],
      chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { sayWhenToCall({ strength: value, came, written: JUST_NOW }); return say({ strength: value }); }),
      whenToCall({ strength, came, written }),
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

/** Resolves to true when something changed. `stored` is one of the server to change, `refused` a job that it did not take. */
export async function askTrouble(date, stored = null, refused = null) {
  let changed = false;
  const before = stored ?? (refused && { ...refused.about, ...refused.moment });
  let strength = before?.strength ?? null;
  /** Whatever the time of the trouble is, who taps now needs to know now. */
  let written = stored ? stored.written : JUST_NOW;
  const today = now().date;
  const start = before ?? (date === today ? now() : { date, time: '' });
  const day = h('input', { type: 'date', id: 'trouble-date', value: start.date, required: true, min: '2000-01-01', max: today });
  const time = h('input', { type: 'time', id: 'trouble-time', value: start.time, required: true });
  const note = noteField(before?.note ?? '');
  const levels = h('div', { class: 'part' });
  const about = () => ({ strength, written, came: momentMs({ date: day.value, time: time.value || '23:59' }) });
  const draw = () => fill(levels, chips('Jak moc', 'strength', STRENGTHS, strength, (value) => { strength = value; written = JUST_NOW; sayWhenToCall(about()); draw(); }), whenToCall(about()));
  [day, time].forEach((input) => input.addEventListener('change', draw));
  draw();
  await sheet(before ? 'Upravit potíže' : 'Není mi po jídle dobře', (close) => {
    const save = async () => {
      const moment = { date: day.value, time: time.value.slice(0, 5) };
      if (momentMs(moment) > Date.now() + 60_000) throw new api.ApiError('Tenhle čas ještě nebyl.', 422);
      const about = { strength, note: note.value.trim() };
      if (stored) {
        try {
          diary.addTrouble(await diary.change(() => rewriteTrouble(stored, { ...moment, ...about, hours: null })));
        } catch (problem) {
          if (problem instanceof Changed) stored = problem.stored;
          throw problem;
        }
      } else if (!await writeTrouble(about, moment, refused)) notice(NOT_SAFE);
      changed = true;
      close();
    };
    return [
      !before && h('p', { class: 'hint' }, 'Když víš, po čem to bylo, označ radši to jídlo: otevři ho a klepni na Nesedlo mi to.'),
      form({ button: stored ? 'Uložit' : 'Zapsat', onsubmit: save },
        levels, h('div', { class: 'pair' }, field('Kdy', day), field('Čas', time)), field('Poznámka (nepovinná)', note)),
      stored && h('button', { type: 'button', class: 'danger', onclick: async () => { await removeTrouble(stored); changed = true; close(); } }, 'Smazat'),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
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
 * When not to wait, once for the whole day, or null; `day` may not be known.
 * Today says it also of what began on the days before.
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
  const urgent = all.find(isUrgent);
  return urgent ? whenToCall(urgent) : null;
}

/** A trouble without a meal in the list of its day; `changed` is called when it was edited. */
export const troubleRow = (trouble, changed) => h('li', {}, h('button', {
  type: 'button', class: 'meal', 'data-focus': `trouble-${trouble.id}`,
  onclick: async () => { if (await askTrouble(trouble.date, trouble)) changed(); },
},
h('span', { class: 'thumbnail' }, icon('feeling')),
h('span', { class: 'meal-text' }, h('strong', { class: 'meal-title' }, TROUBLE), troubleWords(trouble) && h('span', {}, troubleWords(trouble))),
h('span', { class: 'meal-side' }, h('time', {}, clock(trouble.time)))));
