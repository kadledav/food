// What else to do with a written meal: write it again, put a part aside for
// tomorrow, copy it to more days, keep it among the own meals.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { checkCopies, copiesOf, copyTo, takeBackCopies } from '../copies.js';
import { cancel, fill, h, notice, sheet } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { addDays, clock, dayOfMonth, longDay, now, onDay, plural, weekdayNumber } from '../format.js';
import { newKey } from '../key.js';
import { askPortion } from '../parts.js';
import { queue, ready } from '../queue.js';
import { changeMeal, readMeals, saveMeal as keepMeal } from '../repertoire.js';
import { holds } from '../saved.js';
import { steady } from '../touch.js';
import { writeAgain } from '../written.js';

/** At once; more of them would be a mistake rather than a wish. */
const MOST_DAYS = 14;
const WEEKS = 3;
const WEEKDAYS = ['po', 'út', 'st', 'čt', 'pá', 'so', 'ne'];

/** What a copy is doing, and the words for it. */
const STATES = [['written', 'Zapsáno'], ['waiting', 'Zapíše se'], ['refused', 'Nezapsalo se']];

/** `shown` returns the present state of the entry, `title` what to call it, `tapped` as of `seen`: what is copied is what was drawn. */
export function reusing(shown, title, signal, tapped) {
  const done = h('div', { role: 'status' });

  let drawn = '';
  /** Says where the copies are, with the way to take them back. */
  const draw = steady(() => {
    const copies = copiesOf(shown().id);
    const text = JSON.stringify(copies);
    if (text === drawn) return;
    drawn = text;
    const where = (some) => (some.length === 1 ? onDay(some[0].date, now().date) : `na ${plural(some.length, 'den', 'dny', 'dní')}`);
    const lines = STATES.map(([state, words]) => [words, copies.filter((copy) => copy.state === state)]).filter(([, some]) => some.length > 0);
    const undo = async () => {
      await takeBackCopies(shown().id);
      draw();
      notice('Vráceno.');
    };
    const refused = copies.filter(({ state }) => state === 'refused');
    fill(done, copies.length > 0 && h('div', { class: 'written copied' },
      lines.map(([words, some]) => h('p', {}, h('span', {}, h('strong', {}, `${words} ${where(some)}`), some[0].problem && ` ${some[0].problem}`))),
      h('span', { class: 'written-actions' },
        // One that was refused can be put right on its day.
        (copies.length === 1 || refused.length > 0) && h('a', { class: 'button link', href: dayAddress((refused[0] ?? copies[0]).date) }, refused.length > 0 && copies.length > 1 ? 'Ukázat nezapsané' : 'Ukázat'),
        h('button', { type: 'button', class: 'link', onclick: undo }, refused.length === copies.length ? 'Smazat' : copies.length === 1 ? 'Vrátit' : 'Vrátit vše'))));
  }, signal);
  queue.addEventListener('change', draw, { signal });
  /** Hands the copies over; what happens with them is said under the buttons. */
  const copy = async (dates, factor) => {
    const safe = await copyTo(dates, { ...shown(), title: title() }, factor);
    draw();
    if (!safe) notice('Telefon to nedokázal uložit. Nech aplikaci otevřenou, dokud se to nezapíše.');
  };

  const today = async () => {
    tapped();
    const { id, totals, unknown } = shown();
    await writeAgain({ source: { entry: id }, title: title(), totals, unknown: unknown.length > 0, moment: now() });
    location.hash = '#/';
  };

  const tomorrow = async () => {
    const check = tapped();
    const date = addDays(now().date, 1);
    if (copiesOf(shown().id).some((one) => one.date === date)) {
      notice('Na zítřek už to zapsané je.');
      return;
    }
    const factor = await askPortion('Kolik na zítra zbylo?', { about: ['Tenhle záznam zůstane, jak je. Zítřejší porci pak jde ještě změnit.'] });
    if (factor === null) return;
    check();
    await copy([date], factor);
  };

  const days = () => {
    const check = tapped();
    const last = addDays(now().date, 1);
    const own = shown().date;
    const chosen = new Set();
    const there = copiesOf(shown().id).map((copy) => copy.date);
    // Whole weeks, the last one with tomorrow in it.
    const first = addDays(last, -(weekdayNumber(last) - 1) - 7 * (WEEKS - 1));
    return sheet('Zapsat i na jiné dny', (close) => {
      const count = h('p', { class: 'hint', role: 'status' });
      const tell = () => { count.textContent = chosen.size === 0 ? `Ve stejný čas, ${clock(shown().time)}. Vyber jeden nebo víc dní.` : `Vybráno: ${plural(chosen.size, 'den', 'dny', 'dní')}.`; };
      tell();
      const day = (date) => h('button', {
        type: 'button', 'aria-pressed': String(there.includes(date)), disabled: date > last || date === own || there.includes(date),
        'aria-label': `${longDay(date)}${date === own || there.includes(date) ? ', tady už je' : ''}`,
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
          check();
          await copy([...chosen].sort());
          close();
        } }),
        cancel(close),
      ];
    });
  };

  /** Survives closing the sheet, for a try whose answer was lost. */
  let mealKey = newKey();
  const saveMeal = async (name, portions) => {
    const { id, flags, items, unknown } = shown();
    const made = await keepMeal({ key: mealKey, entry_id: id, title: name, portions }).catch(async (problem) => {
      if (!(problem instanceof api.Conflict)) throw problem;
      // Saved before this page was loaded again.
      const there = (await readMeals()).find((meal) => holds(meal, { title: name, items, portions }));
      if (!there) throw problem;
      return there;
    });
    // The earlier try had another name.
    const isAsWanted = holds(made, { title: name, portions });
    if (!isAsWanted) await changeMeal(made.id, { revision: made.revision, title: name, flags, items, unknown, portions });
    mealKey = newKey();
    return made.id;
  };
  const keep = () => {
    const check = tapped();
    return sheet('Uložit mezi moje jídla', (close) => {
      const name = h('input', { id: 'own-title', maxlength: 100, required: true, autocomplete: 'off', value: title() });
      const portions = amount('own-portions', 1, { unit: 'portions', maxlength: 3, inputmode: 'numeric' });
      return [
        form({ button: 'Uložit', onsubmit: async () => {
          const count = numberOf(portions);
          if (!Number.isInteger(count) || count < 1) throw new api.ApiError('Počet porcí zadej jako celé číslo.', 422);
          check();
          const id = await saveMeal(name.value.trim(), count);
          close();
          notice('Uloženo. Příště ho zapíšeš přes Jinak.');
          if (count > 1) location.hash = `#/moje/${id}/kolik/novy`;
        } },
        field('Název', name, 'S hodnotami, jaké tu teď jsou.'),
        field('Na kolik porcí to je', portions, 'Když je tenhle záznam celý hrnec, napiš, na kolik porcí. Pak si půjde dát jen část.')),
        cancel(close),
      ];
    });
  };

  const buttons = h('div', { class: 'reuse' },
    h('button', { type: 'button', onclick: today }, 'Zapsat znovu teď'),
    h('button', { type: 'button', onclick: tomorrow }, 'Zbylo na zítra'),
    h('button', { type: 'button', onclick: days }, 'Na jiné dny'),
    h('button', { type: 'button', onclick: keep }, 'Mezi moje jídla'));
  draw();
  // After a reload the queue has to be read first.
  ready().then(() => checkCopies(shown().id)).then(draw);
  return h('section', {}, h('h2', {}, 'Příště bez focení'), buttons, done);
}
