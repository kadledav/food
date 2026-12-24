// What else to do with a written meal: write it again, put a part aside for
// tomorrow, copy it to more days, keep it among the own meals.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { fill, h, notice, sheet } from '../dom.js';
import { resize } from '../eating.js';
import { field, form } from '../form.js';
import { addDays, clock, dayOfMonth, longDay, now, onDay, plural, weekdayNumber } from '../format.js';
import { newKey } from '../key.js';
import { askPortion } from '../parts.js';
import { writeAgain } from '../written.js';

/** The server writes at most so many copies at once. */
const MOST_DAYS = 14;
const WEEKS = 3;
const WEEKDAYS = ['po', 'út', 'st', 'čt', 'pá', 'so', 'ne'];

/** `shown` returns the present state of the entry, `title` what to call it. */
export function reusing(shown, title) {
  const done = h('div', { role: 'status' });

  /** Says where the copies are, with the way to take them back. */
  const say = (entries) => {
    const [first] = entries;
    const undo = async () => {
      await diary.change(() => Promise.all(entries.map(({ id }) => api.removeEntry(id).catch((problem) => { if (problem.status !== 404) throw problem; }))));
      fill(done);
      notice('Vráceno.');
    };
    fill(done, h('div', { class: 'written' },
      h('p', {}, h('strong', {}, `Zapsáno ${entries.length === 1 ? onDay(first.date, now().date) : `na ${plural(entries.length, 'den', 'dny', 'dní')}`}`)),
      h('span', { class: 'written-actions' },
        entries.length === 1 && h('a', { class: 'button link', href: dayAddress(first.date) }, 'Ukázat'),
        h('button', { type: 'button', class: 'link', onclick: undo }, 'Vrátit'))));
  };

  const today = async () => {
    const { id, totals } = shown();
    await writeAgain({ source: { entry: id }, title: title(), totals, moment: now() });
    location.hash = '#/';
  };

  let tomorrowKey = newKey();
  const tomorrow = async () => {
    const factor = await askPortion('Kolik na zítra zbylo?', { about: ['Tenhle záznam zůstane, jak je. Zítřejší porci pak jde ještě změnit.'] });
    if (factor === null) return;
    const { id, time, meal, portion } = shown();
    const entry = await diary.change(() => api.copyEntry(id, { key: tomorrowKey, date: addDays(now().date, 1), time, meal }));
    tomorrowKey = newKey();
    say([factor === portion ? entry : await diary.change(() => resize(entry, factor))]);
  };

  const days = () => {
    const last = addDays(now().date, 1);
    const own = shown().date;
    const chosen = new Set();
    const key = newKey();
    // Whole weeks, the last one with tomorrow in it.
    const first = addDays(last, -(weekdayNumber(last) - 1) - 7 * (WEEKS - 1));
    return sheet('Zapsat i na jiné dny', (close) => {
      const count = h('p', { class: 'hint', role: 'status' });
      const tell = () => { count.textContent = chosen.size === 0 ? `Ve stejný čas, ${clock(shown().time)}. Vyber jeden nebo víc dní.` : `Vybráno: ${plural(chosen.size, 'den', 'dny', 'dní')}.`; };
      tell();
      const day = (date) => h('button', {
        type: 'button', 'aria-pressed': 'false', disabled: date > last || date === own,
        'aria-label': `${longDay(date)}${date === own ? ', tady už je' : ''}`,
        class: date === now().date ? 'today' : '',
        onclick: ({ currentTarget }) => {
          if (!chosen.delete(date) && chosen.size < MOST_DAYS) chosen.add(date);
          currentTarget.setAttribute('aria-pressed', String(chosen.has(date)));
          tell();
          if (chosen.size === MOST_DAYS) count.textContent += ' Víc najednou nejde.';
        },
      }, dayOfMonth(date));
      return [
        h('div', { class: 'calendar', role: 'group', 'aria-label': 'Dny' },
          WEEKDAYS.map((name) => h('span', { 'aria-hidden': 'true' }, name)),
          Array.from({ length: 7 * WEEKS }, (_, index) => day(addDays(first, index)))),
        count,
        form({ button: 'Zapsat', onsubmit: async () => {
          if (chosen.size === 0) throw new api.ApiError('Vyber aspoň jeden den.', 422);
          const entries = await diary.change(() => api.copyToDays(shown().id, { key, dates: [...chosen].sort() }));
          close();
          say(entries);
        } }),
        h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
      ];
    });
  };

  const keep = () => sheet('Uložit mezi moje jídla', (close) => {
    const name = h('input', { id: 'own-title', maxlength: 100, required: true, autocomplete: 'off', value: title() });
    const key = newKey();
    return [
      form({ button: 'Uložit', onsubmit: async () => {
        await api.saveMeal({ key, entry_id: shown().id, title: name.value.trim() });
        close();
        notice('Uloženo. Příště ho zapíšeš přes Jinak.');
      } }, field('Název', name, 'S hodnotami, jaké tu teď jsou.')),
      h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
    ];
  });

  const buttons = h('div', { class: 'reuse' },
    h('button', { type: 'button', onclick: today }, 'Zapsat znovu teď'),
    h('button', { type: 'button', onclick: tomorrow }, 'Zbylo na zítra'),
    h('button', { type: 'button', onclick: days }, 'Na jiné dny'),
    h('button', { type: 'button', onclick: keep }, 'Mezi moje jídla'));
  return h('section', {}, h('h2', {}, 'Příště bez focení'), buttons, done);
}
