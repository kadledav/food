// "Znovu": everything the person eats again and again, one tap to write it.

import { dayAddress } from '../address.js';
import { ApiError, photoAddress } from '../api.js';
import { knownDay } from '../diary.js';
import { withJobs } from '../reckoning.js';
import { MEAL_JOBS, unsent } from '../queue.js';
import { fill, h, icon, notice } from '../dom.js';
import { grams, kcal, now } from '../format.js';
import { status } from '../parts.js';
import { isSame, portionName } from '../portion.js';
import { fatLimits, meetPerson } from '../person.js';
import { likely, loadRepertoire, matches, photoOf } from '../repertoire.js';
import { refreshing } from '../refresh.js';
import { changeWhen } from '../when.js';
import { writeAgain } from '../written.js';

/**
 * Writes a meal of the list or what `helpingOf` says, as this `kind` of meal if it has one; on another
 * day it asks when it was. `date` null is now.
 */
export async function write({ kind = null, ...what }, date) {
  let moment = date === null || date === now().date ? { ...now(), ...(kind && { meal: kind }) } : null;
  if (!moment) await changeWhen({ date }, (chosen) => { moment = chosen; });
  if (!moment) return;
  const safe = await writeAgain({ ...what, moment });
  if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.');
  // The day shows what was written, with the way back.
  const address = dayAddress(moment.date);
  if ((location.hash || '#/') !== address) location.hash = address;
  else scrollTo({ top: 0, behavior: 'instant' });
}

/** More than one meal may have, whatever is left of the day. */
function fatWords(fat) {
  const limit = fatLimits()?.meal;
  const words = `${grams(fat, limit)} tuku`;
  return limit < fat ? h('span', { class: 'too-fat' }, words, h('span', { class: 'visually-hidden' }, ', víc než limit na jídlo')) : words;
}
/** The portion when it is known not to be the usual one, of a pot always, then the fat, as everywhere, and the energy. */
export const about = ({ portion = 1, helping = null, unknown = false, totals: { fat_high: fat, kcal: energy } }) => [(helping || !isSame(portion, 1)) && portionName(portion),
  fat !== undefined && [unknown && 'nejméně ', fatWords(fat)].filter(Boolean), kcal(energy)]
  .filter(Boolean).flatMap((part, index) => (index > 0 ? [', ', part].flat() : [part].flat()));

/** The screen where one says how much of a recipe; `from` as there. */
export const helpingAddress = (id, from) => `#/moje/${id}/kolik${from ? `/${from}` : ''}`;

/** Less fat than this changes no verdict. */
const TRIFLE = 1;
/**
 * How much fat still fits now, as far as it is known here; null when it is
 * not. What waits in this phone is counted in, which the server cannot do.
 */
function fatLeft(date) {
  const day = date === now().date ? knownDay(date) : null;
  if (!day?.diet) return null;
  const { diet } = withJobs(day, unsent(...MEAL_JOBS, 'takeback')).day;
  return Math.min(diet.left, day.now?.left ?? Infinity);
}
/** The likely fat is over the limit of a meal, or today over what earlier food has left of it. */
function isTooFat({ fat, fat_high: high }, date) {
  const limits = fatLimits();
  if (!limits) return false;
  const left = fatLeft(date);
  return fat > limits.meal || (left !== null && high > TRIFLE && fat > left);
}
/** Is there something to warn about before it is written? `date` null is now. */
export const isDoubtful = ({ unknown, totals }, date) => unknown || isTooFat(totals, date ?? now().date);
/** One tap writes a part of a pot only when there is nothing to warn about first. */
const isToLookAt = (meal, date) => Boolean(meal.helping) && isDoubtful(meal, date);

/**
 * One tap writes the meal, or opens `address`. `done` closes what the row stands in, `more` is
 * said about the meal too.
 */
export function againRow(meal, date, done = () => {}, { more = null, address = isToLookAt(meal, date) ? helpingAddress(meal.own, date === now().date ? null : date) : null } = {}) {
  const photo = meal.photo ?? photoOf(meal.title);
  const look = photo ? 'again pictured' : 'again';
  const attributes = address ? { class: look, href: address } : { type: 'button', class: look, onclick: () => { done(); return write(meal.helping ?? meal, date); } };
  return h(address ? 'a' : 'button', attributes,
    photo && h('img', { class: 'thumbnail', src: photoAddress(photo, 'small'), alt: '', width: 48, height: 48, loading: 'lazy' }),
    h('span', {}, h('strong', {}, meal.title), h('small', {}, about(meal)), more));
}

export async function again({ date, signal }) {
  let offline = false;
  const search = h('input', { type: 'search', id: 'again-search', 'aria-label': 'Hledat jídlo', placeholder: 'Hledat jídlo', autocomplete: 'off', enterkeyhint: 'search' });
  const list = h('div', {});
  let drawn = '';
  const draw = () => {
    const text = search.value.trim();
    const all = likely(now().time);
    const found = all.filter(({ title }) => matches(title, text));
    const shape = JSON.stringify([found, offline, fatLimits()]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list,
      offline && status('missing', 'Bez signálu. Vybrané jídlo se zapíše, jakmile to půjde.'),
      found.length > 0 && h('ul', { class: 'again-list' }, found.map((meal) => h('li', {},
        againRow(meal, date),
        meal.helping ? h('a', { class: 'icon-only button', href: helpingAddress(meal.own, date === now().date ? null : date), 'aria-label': `Jiné množství: ${meal.title}` }, icon('more'))
          : meal.own !== null && h('a', { class: 'icon-only button', href: `#/moje/${meal.own}`, 'aria-label': `Upravit moje jídlo ${meal.title}` }, icon('write'))))),
      found.length === 0 && h('p', { class: 'empty' }, all.length > 0 ? 'Nic takového tu není.' : 'Až něco zapíšeš, najdeš to tady a příště to zapíšeš jedním klepnutím.'));
  };
  search.addEventListener('input', draw);
  const load = refreshing(async () => {
    try {
      await Promise.all([loadRepertoire(), meetPerson()]);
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
      h('a', { class: 'button', href: '#/recept/novy' }, 'Nový recept'),
      h('a', { class: 'button', href: `#/novy/${date}` }, 'Zapsat ručně'),
      h('a', { class: 'button link', href: '#/potraviny' }, 'Vlastní potraviny')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: dayAddress(date) }, 'Zpět')));
}
