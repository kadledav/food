// Fields for the day, the time and the kind of a meal.

import { h } from './dom.js';
import { field } from './form.js';
import { MEALS } from './format.js';

/** `meal` null means that the server decides by the time. */
export function whenFields({ date, time, meal = null }) {
  const day = h('input', { type: 'date', id: 'when-date', value: date, required: true });
  const clock = h('input', { type: 'time', id: 'when-time', value: time, required: true });
  const kind = h('select', { id: 'when-meal' },
    meal === null && h('option', { value: '' }, 'Podle času'),
    MEALS.map(([key, label]) => h('option', { value: key, selected: key === meal }, label)));
  return {
    element: h('div', { class: 'when' }, field('Den', day), field('Čas', clock), field('Jídlo', kind)),
    /** Only what is filled in; `meal` is missing when the server decides. */
    read: () => ({
      date: day.value,
      // Some browsers add seconds.
      time: clock.value.slice(0, 5),
      ...(kind.value && { meal: kind.value }),
    }),
  };
}
