// "Znovu": everything the person eats again and again, one tap to write it.

import { dayAddress } from '../address.js';
import { ApiError, photoAddress } from '../api.js';
import { fill, h, icon, notice } from '../dom.js';
import { isTooFat } from '../fitting.js';
import { grams, kcal, now } from '../format.js';
import { status } from '../parts.js';
import { helpingName, isSame } from '../portion.js';
import { fatLimits, meetPerson } from '../person.js';
import { likely, loadRepertoire, loadYear, named, offers, photoOf } from '../repertoire.js';
import { refreshing } from '../refresh.js';
import { openedFrom, startScan } from '../scans.js';
import { changeWhen } from '../when.js';
import { writeAgain } from '../written.js';
import { productSearch } from './products.js';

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
export const about = ({ portion = 1, helping = null, unknown = false, totals: { fat_high: fat, kcal: energy } }) => [(helping || !isSame(portion, 1)) && helpingName(portion, helping?.weighs),
  fat !== undefined && [unknown && 'nejméně ', fatWords(fat)].filter(Boolean), kcal(energy)]
  .filter(Boolean).flatMap((part, index) => (index > 0 ? [', ', part].flat() : [part].flat()));

/** The screen where one says how much of a recipe; `from` as there. */
export const helpingAddress = (id, from) => `#/moje/${id}/kolik${from ? `/${from}` : ''}`;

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

/** Single foods for the typed text, which nobody has to have eaten before. */
const singleFoods = (foods, date) => h('section', {}, h('h2', {}, 'Jednotlivé potraviny'),
  h('ul', { class: 'again-list' }, foods.map(({ from, name, about: words }) => h('li', {},
    h('a', { class: 'again', href: `#/novy/${date}/${from}/${encodeURIComponent(name)}` }, h('span', {}, h('strong', {}, name), h('small', {}, words)))))));

/** `wanted` is what to look for, empty for a field that is only ready, null to look at the list. */
export async function again({ date, wanted = null, rename, signal }) {
  let offline = false;
  /** Is all of the last year known as the server has it now? */
  let isWhole = false;
  const search = h('input', { type: 'search', id: 'again-search', 'aria-label': 'Hledat jídlo', placeholder: 'Hledat jídlo', autocomplete: 'off', enterkeyhint: 'search', value: wanted ?? '' });
  const isSearching = () => wanted !== null || search.value.trim() !== '';
  const products = productSearch({ signal, changed: () => draw(), choose: async ({ code, name }) => {
    // The way back leads to what was found.
    const back = `#/znovu/${date}/hledat/${encodeURIComponent(search.value.trim())}`;
    rename(back);
    const { key } = await startScan({ barcode: code, moment: date === now().date ? now() : { date }, called: name });
    openedFrom(key, back);
    location.hash = `#/kod/${key}`;
  } });
  const list = h('div', {});
  /** `others` is what became of the products. */
  const nothingFound = (others) => {
    if (!isWhole && !offline) return 'Hledám i\u00a0ve starších jídlech…';
    // Without a signal the line above says where it looks.
    const where = !offline && 'Z\u00a0deníku se hledá ve všem za poslední rok. Starší otevři v\u00a0jeho dni a\u00a0zvol Zapsat znovu teď, nebo ho zapiš ručně.';
    return [others !== 'found' && 'Nic takového tu není.', where].filter(Boolean).join(' ');
  };
  let drawn = '';
  const draw = () => {
    const text = search.value.trim();
    products.follow(text);
    const found = text ? named(text, now().time) : likely(now().time);
    const foods = text ? offers(text, { ofYear: true }) : [];
    const others = products.state();
    const nothing = text ? nothingFound(others) : 'Až něco zapíšeš, najdeš to tady a příště to zapíšeš jedním klepnutím.';
    const shape = JSON.stringify([found, foods, offline, nothing, fatLimits(), others]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list,
      offline && status('missing', `Bez signálu. ${text ? 'Hledá se jen v\u00a0tom, co telefon zná. ' : ''}Vybrané jídlo se zapíše, jakmile to půjde.`),
      found.length > 0 && h('ul', { class: 'again-list' }, found.map((meal) => h('li', {},
        againRow(meal, date),
        meal.helping ? h('a', { class: 'icon-only button', href: helpingAddress(meal.own, date === now().date ? null : date), 'aria-label': `Jiné množství: ${meal.title}` }, icon('more'))
          : meal.own !== null && h('a', { class: 'icon-only button', href: `#/moje/${meal.own}`, 'aria-label': `Upravit moje jídlo ${meal.title}` }, icon('write'))))),
      foods.length > 0 && singleFoods(foods, date),
      found.length + foods.length === 0 && others !== 'searching' && nothing !== '' && h('p', { class: 'empty' }, nothing));
  };
  // The key of the keyboard does what the button does.
  search.addEventListener('keydown', (event) => { if (event.key === 'Enter' && !event.isComposing) products.ask(); });
  const load = refreshing(async () => {
    try {
      await Promise.all([loadRepertoire(), meetPerson()]);
      // Who only looks at the list does not need it.
      if (isSearching()) {
        await loadYear({ isAnew: !isWhole });
        isWhole = true;
      }
      offline = false;
    } catch (problem) {
      if (!(problem instanceof ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    if (signal.aborted) return 'settled';
    draw();
    return offline ? 'offline' : 'settled';
  }, signal);
  let wasSearching = isSearching();
  search.addEventListener('input', () => {
    draw();
    if (!wasSearching && isSearching()) load();
    wasSearching ||= isSearching();
  });
  draw();
  load();
  // Not before the screen is there.
  if (wanted === '') setTimeout(() => search.focus());
  return h('section', { class: 'plain-page' },
    // Under the list nobody would find it.
    h('div', { class: 'heading' }, h('h1', {}, wanted === null ? 'Znovu' : 'Hledat jídlo'), h('a', { class: 'button link', href: '#/recept/novy' }, 'Nový recept')),
    search,
    products.element,
    list,
    h('p', { class: 'links' },
      h('a', { class: 'button', href: `#/novy/${date}` }, 'Zapsat ručně'),
      h('a', { class: 'button link', href: '#/potraviny' }, 'Vlastní potraviny')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: dayAddress(date) }, 'Zpět')));
}
