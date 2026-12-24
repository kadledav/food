// The choice of the diet: a screen after the first login, a part of Settings later.

import { ApiError } from '../api.js';
import { h } from '../dom.js';
import { field, form } from '../form.js';
import { number, parsed } from '../format.js';
import { savePerson } from '../person.js';

/**
 * {element, changed}: the form, and whether something in it is not saved.
 * `stored` returns the latest answer of the server about the profile, `done`
 * gets the new one.
 */
export function dietForm(stored, { enabled, button, done }) {
  const { limits } = stored().profile.diet;
  const watch = h('input', { type: 'checkbox', id: 'diet', role: 'switch', checked: enabled });
  const amount = (id, value) => h('input', { id, inputmode: 'decimal', value: number(value), required: true, maxlength: 6, autocomplete: 'off' });
  const meal = amount('limit-meal', limits.meal);
  const day = amount('limit-day', limits.day);
  const box = h('div', { class: 'limits' },
    h('div', { class: 'pair' }, field('Na jedno jídlo (g)', meal), field('Na celý den (g)', day)),
    h('p', { class: 'hint' }, 'Předvyplněné hodnoty jsou jen orientační. Uprav je podle svého lékaře.'));
  const showLimits = () => {
    box.hidden = !watch.checked;
    meal.disabled = !watch.checked;
    day.disabled = !watch.checked;
  };
  watch.addEventListener('change', showLimits);
  showLimits();

  const save = async () => {
    const { profile } = stored();
    const values = watch.checked ? { meal: parsed(meal.value), day: parsed(day.value) } : limits;
    if (!Object.values(values).every(Number.isFinite)) throw new ApiError('Limity zadej jako čísla, třeba 15 nebo 12,5.', 422);
    done(await savePerson({ ...profile, diet: { enabled: watch.checked, limits: values } }));
  };
  const state = () => JSON.stringify([watch.checked, watch.checked && [meal.value, day.value].map(parsed)]);
  let saved = state();
  const element = form({ button, onsubmit: async () => { await save(); saved = state(); } },
    h('label', { class: 'switch', for: 'diet' }, h('span', {}, 'Hlídat tuk'), watch),
    box);
  return { element, changed: () => state() !== saved };
}

export const firstChoice = (stored, done) => h('section', { class: 'account' },
  h('h1', {}, 'Hlídat tuk?'),
  h('p', {}, 'U každého jídla uvidíš, jak se vejde do limitu, a kolik tuku ti na dnešek zbývá. Změnit to jde kdykoli v nastavení.'),
  dietForm(() => stored, { enabled: true, button: 'Pokračovat', done }).element);
