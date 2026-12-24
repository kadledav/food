// "Znovu": everything the person eats again and again, one tap to write it.

import { dayAddress } from '../address.js';
import { ApiError } from '../api.js';
import { fill, h, icon, notice } from '../dom.js';
import { grams, kcal, now } from '../format.js';
import { status } from '../parts.js';
import { isSame, portionName } from '../portion.js';
import { likely, loadRepertoire, matches } from '../repertoire.js';
import { refreshing } from '../refresh.js';
import { changeWhen } from '../when.js';
import { writeAgain } from '../written.js';

/** Writes a meal of the list, as this `kind` of meal if it has one; on another day it asks when it was. `date` null is now. */
async function write({ source, title, totals, kind = null }, date) {
  let moment = date === null || date === now().date ? { ...now(), ...(kind && { meal: kind }) } : null;
  if (!moment) await changeWhen({ date }, (chosen) => { moment = chosen; });
  if (!moment) return;
  const safe = await writeAgain({ source, title, totals, moment });
  if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.');
  // The day shows what was written, with the way back.
  const address = dayAddress(moment.date);
  if ((location.hash || '#/') !== address) location.hash = address;
  else scrollTo({ top: 0, behavior: 'instant' });
}

/** The portion when it is known not to be the usual one, then the fat, as everywhere, and the energy. */
const about = ({ portion = 1, totals: { fat_high: fat, kcal: energy } }) => [!isSame(portion, 1) && portionName(portion), fat !== undefined && `${grams(fat)} tuku`, kcal(energy)].filter(Boolean).join(', ');

/** One tap writes the meal. `done` closes what the row stands in, `more` is said about the meal too. */
export const againRow = (meal, date, done = () => {}, more = null) => h('button', { type: 'button', class: 'again', onclick: () => { done(); return write(meal, date); } },
  h('strong', {}, meal.title), h('small', {}, about(meal)), more);

export async function again({ date, signal }) {
  let offline = false;
  const search = h('input', { type: 'search', id: 'again-search', 'aria-label': 'Hledat jídlo', placeholder: 'Hledat jídlo', autocomplete: 'off', enterkeyhint: 'search' });
  const list = h('div', {});
  let drawn = '';
  const draw = () => {
    const text = search.value.trim();
    const all = likely(now().time);
    const found = all.filter(({ title }) => matches(title, text));
    const shape = JSON.stringify([found, offline]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list,
      offline && status('missing', 'Bez signálu. Vybrané jídlo se zapíše, jakmile to půjde.'),
      found.length > 0 && h('ul', { class: 'again-list' }, found.map((meal) => h('li', {},
        againRow(meal, date),
        meal.own !== null && h('a', { class: 'icon-only button', href: `#/moje/${meal.own}`, 'aria-label': `Upravit moje jídlo ${meal.title}` }, icon('write'))))),
      found.length === 0 && h('p', { class: 'empty' }, all.length > 0 ? 'Nic takového tu není.' : 'Až něco zapíšeš, najdeš to tady a příště to zapíšeš jedním klepnutím.'));
  };
  search.addEventListener('input', draw);
  const load = refreshing(async () => {
    try {
      await loadRepertoire();
      offline = false;
    } catch (problem) {
      if (!(problem instanceof ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    if (signal.aborted) return 'settled';
    draw();
    return offline ? 'offline' : 'settled';
  }, signal);
  draw();
  load();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Znovu'),
    search,
    list,
    h('p', { class: 'links' },
      h('a', { class: 'button', href: `#/novy/${date}` }, 'Zapsat ručně'),
      h('a', { class: 'button link', href: '#/potraviny' }, 'Vlastní potraviny')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: dayAddress(date) }, 'Zpět')));
}
