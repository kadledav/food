// "Znovu": everything the person eats again and again, one tap to write it.

import { dayAddress } from '../address.js';
import { ApiError, photoAddress } from '../api.js';
import { fill, h, icon, notice } from '../dom.js';
import { isTooFat } from '../fitting.js';
import { grams, kcal, now, shortDay } from '../format.js';
import { helpingName, isSame } from '../portion.js';
import { fatLimits, meetPerson } from '../person.js';
import { isWholeYear, likely, loadRepertoire, loadYear, named, offers, photoOf } from '../repertoire.js';
import { refreshing } from '../refresh.js';
import { openedFrom, startScan } from '../scans.js';
import { standing } from '../standing.js';
import { steady, untouched } from '../touch.js';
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
export const helpingAddress = (id, from) => `#/meals/${id}/portion${from ? `/${from}` : ''}`;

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

/**
 * From when are these that the phone shows: "k 25. 12." or "k 25. 12., starší jídla k 20. 12.", null when nobody knows.
 * It is said once for all of them: in each row it would move the others when it comes.
 */
function asOfWords(old) {
  const [lately, before] = [false, true].map((ofYear) => old.find((one) => one.asOf && Boolean(one.ofYear) === ofYear)?.asOf);
  if (!lately && !before) return null;
  const on = (date) => `k ${shortDay(date)}`.replaceAll(' ', '\u00a0');
  return lately && before && lately !== before ? `${on(lately)}, starší jídla ${on(before)}` : on(lately ?? before);
}

/** Single foods for the typed text, which nobody has to have eaten before. */
const singleFoods = (foods, date) => h('section', {}, h('h2', {}, 'Jednotlivé potraviny'),
  h('ul', { class: 'again-list' }, foods.map((food) => h('li', {},
    h('a', { class: 'again', href: `#/new-entry/${date}/${food.from}/${encodeURIComponent(food.name)}` }, h('span', {}, h('strong', {}, food.name), h('small', {}, food.about)))))));

/** Without an answer for so long, what is shown says from when it is: sooner it would only flicker. */
const SOON_MS = 400;

/** `wanted` is what to look for, empty for a field that is only ready, null to look at the list. */
export async function again({ date, wanted = null, rename, signal }) {
  let offline = false;
  /** Of the last year: `waiting` before the first answer, `known` as the server has it, or `failed`. */
  let year = 'waiting';
  /** Of the list: `waiting` for the first answer, `late` when it takes long, or `known`. */
  let latest = 'waiting';
  /** May the phone have it from before a change? */
  const isOld = ({ ofYear }) => offline || latest === 'late' || (ofYear && year !== 'known');
  const search = h('input', { type: 'search', id: 'again-search', 'aria-label': 'Hledat jídlo', placeholder: 'Hledat jídlo', autocomplete: 'off', enterkeyhint: 'search', value: wanted ?? '' });
  const isSearching = () => wanted !== null || search.value.trim() !== '';
  const products = productSearch({ signal, changed: () => draw(), choose: async ({ code, name }) => {
    // The way back leads to what was found.
    const back = `#/again/${date}/search/${encodeURIComponent(search.value.trim())}`;
    rename(back);
    const { key } = await startScan({ barcode: code, moment: date === now().date ? now() : { date }, called: name });
    openedFrom(key, back);
    location.hash = `#/scan/${key}`;
  } });
  const list = h('div', {});
  /** `others` is what became of the products. */
  const nothingFound = (others) => {
    if (year === 'waiting' && !offline) return '';
    // Otherwise the line above says where it looks.
    const where = year === 'known' && !offline && `${isWholeYear() ? 'Z\u00a0deníku se hledá ve všem za poslední rok.' : 'Z\u00a0deníku se hledá v\u00a0tom, co bylo za poslední rok nejčastěji.'} Starší otevři v\u00a0jeho dni a\u00a0zvol Zapsat znovu teď, nebo ho zapiš ručně.`;
    return [others !== 'found' && 'Nic takového tu není.', where].filter(Boolean).join(' ');
  };
  const told = standing();
  /** What stands in the bar, `old` are those that may have other values now. */
  const tell = (text, old) => {
    const asOf = asOfWords(old);
    const known = `co telefon zná${asOf ? ` ${asOf}` : ''}`;
    // An abbreviated month has its full stop already.
    const end = asOf ? '' : '.';
    if (offline) return told.say(`Bez signálu. ${text ? 'Hledá se jen v\u00a0tom' : 'Je tu jen to'}, ${known}${end} Vybrané jídlo se zapíše, jakmile to půjde.`);
    if (latest === 'late') return told.say(`Čeká se na server. Zatím je tu to, ${known}${end}`, 'waiting');
    if (!text || year === 'known') return told.say(null);
    return year === 'waiting' ? told.say(`Hledám i\u00a0ve starších jídlech…${asOf ? ` Zatím je tu to, ${known}` : ''}`, 'waiting')
      : told.say(`Starší jídla se teď nepodařilo načíst, zkouší se to dál. Zatím se hledá v\u00a0tom, ${known}${end}`);
  };
  let drawn = '';
  const draw = steady(() => {
    const text = search.value.trim();
    products.follow(text);
    const found = text ? named(text, now().time) : likely(now().time);
    const foods = text ? offers(text, { ofYear: true }) : [];
    const others = products.state();
    const nothing = text ? nothingFound(others) : 'Až něco zapíšeš, najdeš to tady a příště to zapíšeš jedním klepnutím.';
    tell(text, [...found, ...foods].filter(isOld));
    const shape = JSON.stringify([found, foods, nothing, fatLimits(), others]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list,
      found.length > 0 && h('ul', { class: 'again-list' }, found.map((meal) => h('li', {},
        againRow(meal, date),
        meal.helping ? h('a', { class: 'icon-only button', href: helpingAddress(meal.own, date === now().date ? null : date), 'aria-label': `Jiné množství: ${meal.title}` }, icon('more'))
          : meal.own !== null && h('a', { class: 'icon-only button', href: `#/meals/${meal.own}`, 'aria-label': `Upravit moje jídlo ${meal.title}` }, icon('write'))))),
      foods.length > 0 && singleFoods(foods, date),
      found.length + foods.length === 0 && others !== 'searching' && nothing !== '' && h('p', { class: 'empty' }, nothing));
  }, signal);
  // The key of the keyboard does what the button does.
  search.addEventListener('keydown', (event) => { if (event.key === 'Enter' && !event.isComposing) products.ask(); });
  /** Resolves to whether the server answered. */
  const answered = async (request) => {
    try {
      await request();
      return true;
    } catch (problem) {
      if (!(problem instanceof ApiError) || !problem.passing) throw problem;
      return false;
    }
  };
  const load = refreshing(async () => {
    offline = !await answered(() => Promise.all([loadRepertoire(), meetPerson()]));
    await untouched();
    if (!offline) latest = 'known';
    if (signal.aborted) return 'settled';
    draw();
    // Who only looks at the list does not need it. It is large, so without it the signal may still be there.
    if (!offline && isSearching()) {
      year = await answered(loadYear) ? 'known' : 'failed';
      await untouched();
      if (signal.aborted) return 'settled';
      draw();
    }
    return offline || year === 'failed' ? 'offline' : 'settled';
  }, signal);
  let wasSearching = isSearching();
  search.addEventListener('input', () => {
    draw();
    if (!wasSearching && isSearching()) load();
    wasSearching ||= isSearching();
  });
  draw();
  load();
  setTimeout(async () => {
    await untouched();
    if (latest !== 'waiting' || signal.aborted) return;
    latest = 'late';
    draw();
  }, SOON_MS);
  // Not before the screen is there.
  if (wanted === '') setTimeout(() => search.focus());
  return h('section', { class: 'plain-page' },
    // Under the list nobody would find it.
    h('div', { class: 'heading' }, h('h1', {}, wanted === null ? 'Znovu' : 'Hledat jídlo'), h('a', { class: 'button link', href: '#/recipes/new' }, 'Nový recept')),
    search,
    products.element,
    list,
    h('p', { class: 'links' },
      h('a', { class: 'button', href: `#/new-entry/${date}` }, 'Zapsat ručně'),
      h('a', { class: 'button link', href: '#/foods' }, 'Vlastní potraviny')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, told.element, h('a', { class: 'button', href: dayAddress(date) }, 'Zpět')));
}
