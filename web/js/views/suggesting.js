// "Co si dát": which of the usual meals fit whole into the rest of today. The
// server chooses them; one tap writes a meal, with the way back on the day.

import { ApiError, suggestions } from '../api.js';
import { fill, h } from '../dom.js';
import { field } from '../form.js';
import { grams, gramsLeft, kcal, MEALS, now, plural } from '../format.js';
import { holds, isStuck, uncountedWords, watchHolding } from '../holding.js';
import { status } from '../parts.js';
import { fatLimits, meetPerson } from '../person.js';
import { refreshing } from '../refresh.js';
import { isRecipe, loadRepertoire, ownMeal } from '../repertoire.js';
import { steady, untouched } from '../touch.js';
import { fittingAdvice, forMeal, shortAdvice } from '../verdict.js';
import { uncounted } from './uncounted.js';
import { againRow, helpingAddress } from './again.js';

/** Fewer grams of fiber are not worth a word. */
const RICH_FIBER = 5;

/** What is left; `sure` when all of today is known. */
function leftWords({ fat, kcal: energy }, sure) {
  // Each with its words for when there is some, and for when there is none.
  const all = [
    fat !== null && [fat > 0 && `${gramsLeft(fat)} tuku`, 'žádný tuk', 'tuk už žádný'],
    energy !== null && [energy > 0 && kcal(energy), 'žádná energie', 'energie už žádná'],
  ].filter(Boolean);
  if (all.length === 0) return null;
  const some = all.filter(([amount]) => amount);
  if (some.length === 0) return h('p', {}, 'Na dnešek už nezbývá ', h('strong', {}, all.length === 2 ? 'žádný tuk ani energie' : all[0][1]), '.');
  const gone = all.find(([amount]) => !amount);
  return h('p', {}, `Dnes zbývá ${sure ? '' : 'nejvýš '}`, h('strong', {}, some.map(([amount]) => amount).join(' a\u00a0')), gone && `, ${gone[2]}`, '.');
}

const COUNTS = ['', 'Jedno časté jídlo', 'Dvě častá jídla', 'Tři častá jídla', 'Čtyři častá jídla'];
/** "Dvě častá jídla už dnes byla.": `one`, `few` and `many` are the end of the sentence. */
const often = (count, one, few, many) => count > 0 && `${COUNTS[count] ?? `${count} častých jídel`} ${count === 1 ? one : count < 5 ? few : many}.`;

/** What a meal does not fit into, in the numbers that are left; `sure` as above. */
function limitWords(why, { fat, meal_fat: ofMeal, kcal: energy }, meal, sure) {
  const limit = fatLimits()?.meal;
  const only = sure ? 'jen' : 'nejvýš';
  if (why === 'fat') return fat > 0 ? `na dnešek zbývá ${fat < 1 ? 'jen' : only} ${gramsLeft(fat)}` : 'na dnešek už tuk nezbývá';
  if (why === 'energy') return energy > 0 ? `na dnešek zbývá ${only} ${kcal(energy)}` : 'na dnešek už žádná nezbývá';
  if (ofMeal != null && limit && ofMeal < limit) return ofMeal > 0 ? `${forMeal(meal)} už zbývá ${ofMeal < 1 ? 'jen' : only} ${gramsLeft(ofMeal)}` : `${forMeal(meal)} už tuk nezbývá`;
  return limit ? `limit na jedno jídlo je ${grams(limit)}` : 'to je přes limit na jedno jídlo';
}

/** The meals that somebody may look for in vain, each with its reason. */
const notFitting = ({ left, left_out: { examples = [] }, meal }, sure) => examples.length > 0 && h('section', {},
  h('h2', {}, 'Teď se nevejde'),
  h('ul', { class: 'not-fitting' }, examples.map(({ title, fat_high: fat, why }) => h('li', {},
    h('strong', {}, title), h('span', {}, `${why === 'energy' ? 'Moc energie' : `${grams(fat, why === 'meal_fat' ? fatLimits()?.meal : left.fat)} tuku`}, ${limitWords(why, left, meal, sure)}.`)))));

/** Why the others of the usual meals are not here, empty when all are. */
function leftOutWords({ fat, meal_fat: mealFat, energy, today, troubles, unknown, examples = [] }) {
  const rest = (count, why) => count - examples.filter((one) => one.why === why).length;
  const many = (what) => [`má víc ${what}`, `mají víc ${what}`, `má víc ${what}`];
  return [
    often(rest(fat, 'fat'), ...many('tuku, než na dnešek zbývá')),
    often(rest(mealFat, 'meal_fat'), ...many('tuku, než se vejde do jednoho jídla')),
    often(rest(energy, 'energy'), ...many('energie, než na dnešek zbývá')),
    often(unknown, 'chybí, protože se neví, kolik má tuku', 'chybí, protože se neví, kolik mají tuku', 'chybí, protože se neví, kolik mají tuku'),
    often(today, 'už dnes bylo', 'už dnes byla', 'už dnes bylo'),
    often(troubles, 'chybí, protože po něm byly často potíže', 'chybí, protože po nich byly často potíže', 'chybí, protože po nich byly často potíže'),
  ].filter(Boolean).join(' ');
}

/** Is this own meal cooked for more portions? */
const isPot = (id) => id !== null && ownMeal(id) !== null && isRecipe(ownMeal(id));

/** Is there a limit or a target for the food to fit into? */
const isBound = ({ fat, kcal: energy }) => fat !== null || energy !== null;
const isAnyLeft = ({ fat, kcal: energy }) => fat > 0 || energy > 0;

/** Is the limit of a meal the only thing that they do not fit? */
const isOverMeal = ({ meal_fat: mealFat, fat, energy }) => mealFat > 0 && fat === 0 && energy === 0;

function emptyWords({ left, left_out: out }) {
  if (left.fat === 0) return 'Dnešní tuk je vyčerpaný, takže se celé nevejde žádné z častých jídel.';
  if (isOverMeal(out)) return 'Žádné z\u00a0častých jídel se celé nevejde do limitu tuku na jedno jídlo.';
  if (out.fat > 0 || out.meal_fat > 0 || out.energy > 0) return 'Celé se teď nevejde žádné z častých jídel.';
  if (out.today > 0 || out.troubles > 0 || out.unknown > 0) return 'Z\u00a0častých jídel teď žádné další nezbývá.';
  return 'Zatím není z čeho vybírat. Až nějaké jídlo zapíšeš víckrát, najdeš ho tady.';
}

/** `meal` is the kind to begin with, else the one of the present time. */
export function suggesting({ meal, session, signal }) {
  /** What the server said last, null before the first answer. */
  let shown = null;
  /** When it was asked for. */
  let at;
  const isHolding = () => shown !== null && holds(at, session().today);
  let problem = null;
  /** The kind of meal, null for the one of the present time. */
  let chosen = MEALS.some(([key]) => key === meal) ? meal : null;
  const kind = h('select', { id: 'suggested-meal' }, MEALS.map(([key, label]) => h('option', { value: key }, label)));
  const body = h('div', { class: 'plain-page-part', role: 'status' });

  const isPartial = () => uncountedWords(session().today) !== null;
  const row = ({ meal_id: own, entry_id: past, title, totals, flags, verdict, why }) => h('li', {}, againRow(
    { source: own === null ? { entry: past } : { meal: own }, title, totals, kind: chosen }, null, () => {},
    {
      more: [
        verdict && verdict.level !== 'ok' && (isPartial() ? shortAdvice({ verdict, flags }, true) : fittingAdvice({ verdict, flags })),
        totals.fiber >= RICH_FIBER && h('small', {}, `${grams(totals.fiber)} vlákniny`),
        why.troubles > 0 && h('small', {}, `${why.troubles}krát po něm byly potíže`),
      ],
      // Of a pot one takes how much one wants.
      address: isPot(own) ? helpingAddress(own, 'suggestions') : null,
    },
  ));

  const draw = steady(() => {
    const unknown = shown?.missing ?? 0;
    const held = isHolding();
    const partial = uncounted(session().today);
    const sure = unknown === 0 && !uncountedWords(session().today)?.isMeal;
    // With nothing to offer it is said in the place of the list.
    const isSaid = shown?.suggestions.length === 0 && isOverMeal(shown.left_out) && !shown.left_out.examples?.length;
    if (shown) kind.value = shown.meal;
    fill(body,
      problem && status('missing', problem),
      !held && !problem && (isStuck(session().today) ? status('sending', 'Co se ještě vejde, se zjistí, až se odešle, co čeká v\u00a0telefonu.') : h('p', { class: 'hint loading' }, 'Načítá se…')),
      held && [
        partial,
        leftWords(shown.left, sure),
        unknown > 0 && status('missing', `${plural(unknown, 'dnešní jídlo tu není započítané celé', 'dnešní jídla tu nejsou započítaná celá', 'dnešních jídel tu není započítaných celých')}${isAnyLeft(shown.left) ? ', takže ve skutečnosti zbývá míň' : ''}.`),
        shown.suggestions.length > 0
          ? [h('ul', { class: 'again-list' }, shown.suggestions.map(row)),
            h('p', { class: 'hint' }, isBound(shown.left) && !partial ? 'Každé z nich se vejde celé, klepnutím ho zapíšeš.' : partial ? 'Klepnutím jídlo zapíšeš.' : 'Tohle jíš často. Klepnutím jídlo zapíšeš.')]
          : h('p', { class: 'empty' }, emptyWords(shown)),
        notFitting(shown, sure),
        h('p', { class: 'hint' }, leftOutWords(isSaid ? { ...shown.left_out, meal_fat: 0 } : shown.left_out)),
      ]);
  }, signal);

  const load = refreshing(async () => {
    const asked = chosen;
    const from = Date.now();
    try {
      const [fresh] = await Promise.all([suggestions(asked), meetPerson()]);
      if (fresh.suggestions.some(({ meal_id: own }) => own !== null && !ownMeal(own))) await loadRepertoire();
      if (asked !== chosen || signal.aborted) return 'settled';
      shown = fresh;
      at = from;
      problem = null;
    } catch (error) {
      if (!(error instanceof ApiError) || !error.passing) throw error;
      // An older choice could be a wrong one by now.
      shown = null;
      problem = error.unreachable ? 'Bez signálu nejde zjistit, co se ještě vejde.' : error.message;
    }
    await untouched();
    if (!signal.aborted) draw();
    return problem ? 'offline' : 'settled';
  }, signal);

  kind.addEventListener('change', () => {
    chosen = kind.value;
    shown = null;
    draw();
    load();
  });
  watchHolding(isHolding, { draw, ask: load }, signal);
  kind.value = chosen ?? '';
  draw();
  load();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Co si dát'),
    field('Které jídlo', kind),
    body,
    h('a', { class: 'button', href: `#/again/${now().date}` }, 'Další jídla'),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}
