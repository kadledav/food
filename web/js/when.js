// Choosing the day, the time and the kind of a meal.

import { ApiError } from './api.js';
import { cancel, confirmed, fill, h, sheet } from './dom.js';
import { field, form } from './form.js';
import { addDays, clock, MEALS, now, said, shortDay } from './format.js';

/**
 * [from when it is the usual one, kind, its common time]. The first column is
 * the rule of the server (Meal::usual_at), which it applies only to new meals.
 * Both are only filled into the fields: the person sees them and can change them.
 */
const USUAL = [
  ['21:00', 'late_snack', '21:30'],
  ['17:00', 'dinner', '18:30'],
  ['14:00', 'afternoon_snack', '15:30'],
  ['11:00', 'lunch', '12:30'],
  ['09:30', 'morning_snack', '10:00'],
  ['04:00', 'breakfast', '08:00'],
  ['00:00', 'late_snack', '21:30'],
];
export const kindAt = (time) => USUAL.find(([from]) => time >= from)[1];
/** The common time of a kind of meal. */
export const timeOf = (meal) => USUAL.find(([, kind]) => kind === meal)[2];

/**
 * The fields. `time` and `meal` are empty when they are not known. The kind
 * follows the time until the person chooses it.
 */
function whenFields({ date, time = '', meal = '' }) {
  // Only what was put aside for tomorrow stands on a day to come.
  const latest = () => (date > now().date ? date : now().date);
  const day = h('input', { type: 'date', id: 'when-date', value: date, required: true, min: '2000-01-01', max: latest() });
  const clock = h('input', { type: 'time', id: 'when-time', value: time });
  const undecided = h('option', { value: '' }, 'Vyber, nebo zadej čas');
  const kind = h('select', { id: 'when-meal' }, undecided, MEALS.map(([key, label]) => h('option', { value: key }, label)));
  kind.value = meal || (time && kindAt(time));
  undecided.hidden = kind.value !== '';
  let chosenKind = false;
  let chosenTime = time !== '';
  clock.addEventListener('input', () => {
    chosenTime = clock.value !== '';
    if (!chosenKind && chosenTime) kind.value = kindAt(clock.value);
    undecided.hidden = kind.value !== '';
  });
  kind.addEventListener('change', () => {
    chosenKind = kind.value !== '';
    if (chosenKind && !chosenTime) clock.value = timeOf(kind.value);
    undecided.hidden = chosenKind;
  });
  // The day may have changed since the fields were drawn.
  day.addEventListener('focus', () => { day.max = latest(); });

  // Some browsers add seconds.
  const state = () => ({ date: day.value, time: clock.value.slice(0, 5), meal: kind.value });
  return {
    element: h('div', { class: 'when' }, field('Den', day), field('Čas', clock), field('Jídlo', kind)),
    state,
    read: () => {
      const { date: chosen, time: at, meal: what } = state();
      if (chosen > latest()) throw new ApiError('Budoucí den zapsat nejde.', 422);
      if (!what) throw Object.assign(new ApiError('Vyber, které jídlo to bylo, nebo zadej čas.', 422), { input: kind });
      return { date: chosen, time: at || timeOf(what), meal: what };
    },
  };
}

/**
 * The moment of a new meal: one line when it is known, else the fields.
 * `state` is what is filled in, to start from it later; `read` is for the
 * server and throws an ApiError when something is missing.
 */
export function whenChoice(start) {
  const element = h('div', {});
  let known = start;
  let fields = null;
  const line = () => {
    fields = null;
    const text = said(known, now().date);
    fill(element, h('p', { class: 'capture-when' },
      h('span', {}, text[0].toUpperCase() + text.slice(1)),
      h('button', { type: 'button', class: 'link', onclick: () => { open(); element.querySelector('input').focus(); } }, 'Změnit čas')));
  };
  const open = () => {
    fields = whenFields(known);
    fill(element, fields.element);
  };
  const use = (moment) => {
    known = moment;
    if (moment.time && !moment.meal) line();
    else open();
  };
  use(start);
  return {
    element,
    state: () => fields?.state() ?? known,
    read: () => fields?.read() ?? { date: known.date, time: known.time },
    use,
    /** After midnight "today" is another day. */
    renew: () => { if (!fields) line(); },
  };
}

/** When the photo was taken, `at` {date, time}, with a button that makes it the time of the meal; null when it is that already. */
export function takenOffer(at, { date, time }, use) {
  if (!at || (at.date === date && at.time === time)) return null;
  return h('p', { class: 'capture-when' },
    h('span', {}, `Vyfoceno ${at.date < addDays(now().date, -1) ? `${shortDay(at.date)} ${clock(at.time)}` : said(at, now().date)}`),
    h('button', { type: 'button', class: 'link', 'data-focus': 'taken', onclick: () => use(at) }, 'Použít ten čas'));
}

/** A sheet that changes the moment of a meal; `save` gets the new one. */
export function changeWhen(moment, save) {
  const when = whenFields(moment);
  const before = JSON.stringify(when.state());
  return sheet('Kdy to bylo', (close, leave) => [
    form({ button: 'Uložit', onsubmit: async () => { await save(when.read()); close(); }, culprit: ({ input }) => input }, when.element),
    cancel(leave),
  ], {
    mayLeave: () => JSON.stringify(when.state()) === before
      || confirmed('Zahodit změnu?', 'Den a čas zůstanou, jak byly.', 'Zahodit', 'Zůstat'),
  });
}
