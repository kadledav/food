// "Co si dát": which of the usual meals fit whole into the rest of today. The
// server chooses them; one tap writes a meal, with the way back on the day.

import { ApiError, suggestions } from '../api.js';
import { fill, h } from '../dom.js';
import { field } from '../form.js';
import { gramsLeft, kcal, MEALS, now, plural } from '../format.js';
import { status } from '../parts.js';
import { MEAL_JOBS, onItsWay, queue } from '../queue.js';
import { refreshing } from '../refresh.js';
import { fittingAdvice } from '../verdict.js';
import { againRow } from './again.js';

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

/** Why some of the usual meals are not here, empty when all are. */
function leftOutWords({ fat, energy, today, troubles }) {
  const reasons = [
    fat > 0 && `${fat} kvůli tuku`,
    energy > 0 && `${energy} kvůli energii`,
    today > 0 && `${today}, ${today === 1 ? 'které' : 'která'} už dnes ${today === 1 ? 'bylo' : 'byla'}`,
    troubles > 0 && `${troubles}, po ${troubles === 1 ? 'kterém' : 'kterých'} byly často potíže`,
  ].filter(Boolean);
  return reasons.length > 0 ? `Z častých jídel tu chybí: ${reasons.join('; ')}.` : '';
}

/** Is there a limit or a target for the food to fit into? */
const isBound = ({ fat, kcal: energy }) => fat !== null || energy !== null;
const isAnyLeft = ({ fat, kcal: energy }) => fat > 0 || energy > 0;

function emptyWords({ left, left_out: out }) {
  if (left.fat === 0) return 'Dnešní tuk je vyčerpaný, takže se celé nevejde žádné z častých jídel.';
  if (out.fat > 0 || out.energy > 0) return 'Celé se teď nevejde žádné z častých jídel.';
  if (out.today > 0 || out.troubles > 0) return 'Z\u00a0častých jídel teď žádné další nezbývá.';
  return 'Zatím není z čeho vybírat. Až nějaké jídlo zapíšeš víckrát, najdeš ho tady.';
}

/** `meal` is the kind to begin with, else the one of the present time. */
export function suggesting({ meal, session, signal }) {
  /** What the server said last, null before the first answer. */
  let shown = null;
  let problem = null;
  /** The kind of meal, null for the one of the present time. */
  let chosen = MEALS.some(([key]) => key === meal) ? meal : null;
  const kind = h('select', { id: 'suggested-meal' }, MEALS.map(([key, label]) => h('option', { value: key }, label)));
  const body = h('div', { class: 'plain-page-part', role: 'status' });

  const row = ({ meal_id: own, entry_id: past, title, totals, flags, verdict, why }) => h('li', {}, againRow(
    { source: own === null ? { entry: past } : { meal: own }, title, totals, kind: chosen }, null, () => {},
    [
      verdict && verdict.level !== 'ok' && fittingAdvice({ verdict, flags }),
      why.troubles > 0 && h('small', {}, `${why.troubles}krát po něm byly potíže`),
    ],
  ));

  const draw = () => {
    // The server cannot count what is still in this phone.
    const waiting = onItsWay(...MEAL_JOBS).filter(({ moment }) => moment.date === session().today).length;
    const unknown = (shown?.missing ?? 0) + waiting;
    if (shown) kind.value = shown.meal;
    fill(body,
      problem && status('missing', problem),
      !shown && !problem && h('p', { class: 'hint loading' }, 'Načítá se…'),
      shown && [
        leftWords(shown.left, unknown === 0),
        unknown > 0 && status('missing', `${plural(unknown, 'dnešní jídlo tu není započítané', 'dnešní jídla tu nejsou započítaná', 'dnešních jídel tu není započítaných')}${isAnyLeft(shown.left) ? ', takže ve skutečnosti zbývá míň' : ''}.`),
        shown.suggestions.length > 0
          ? h('ul', { class: 'again-list' }, shown.suggestions.map(row))
          : h('p', { class: 'empty' }, emptyWords(shown)),
        h('p', { class: 'hint' }, [shown.suggestions.length > 0 && (isBound(shown.left) ? 'Každé z nich se vejde celé, klepnutím ho zapíšeš.' : 'Tohle jíš často. Klepnutím jídlo zapíšeš.'), leftOutWords(shown.left_out)].filter(Boolean).join(' ')),
      ]);
  };

  const load = refreshing(async () => {
    const asked = chosen;
    try {
      const fresh = await suggestions(asked);
      if (asked !== chosen || signal.aborted) return 'settled';
      shown = fresh;
      problem = null;
    } catch (error) {
      if (!(error instanceof ApiError) || !error.passing) throw error;
      // An older choice could be a wrong one by now.
      shown = null;
      problem = error.unreachable ? 'Bez signálu nejde zjistit, co se ještě vejde.' : error.message;
    }
    if (!signal.aborted) draw();
    return problem ? 'offline' : 'settled';
  }, signal);

  kind.addEventListener('change', () => {
    chosen = kind.value;
    shown = null;
    draw();
    load();
  });
  queue.addEventListener('sent', load, { signal });
  kind.value = chosen ?? '';
  draw();
  load();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Co si dát'),
    field('Které jídlo', kind),
    body,
    h('a', { class: 'button', href: `#/znovu/${now().date}` }, 'Všechna jídla'),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}
