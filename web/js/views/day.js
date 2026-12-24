// The home screen: what is left of the day, the last days, the meals.

import { dayAddress } from '../address.js';
import { ApiError } from '../api.js';
import * as diary from '../diary.js';
import { energyLine, watched } from '../energy.js';
import { holds, watchHolding } from '../holding.js';
import { answerOf, scanName, scans } from '../scans.js';
import { followRecipes } from '../recipes.js';
import { followTables, tableState } from '../tables.js';
import { announce, confirmed, fill, h, icon, keeper, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { backToForm, mendAddress } from '../mending.js';
import { brief, addDays, clock, dayName, dayOfMonth, grams, gramsOf, kcal, kilograms, longDay, mealName, momentOf, now, outOf, plural, shortDay, shortWeekday } from '../format.js';
import { askPortion, balance, butter, fatRange, questionTitle, status, thumbnail, title } from '../parts.js';
import { isLosing, meetPerson } from '../person.js';
import { portionName } from '../portion.js';
import { nextOffer } from '../offering.js';
import * as questions from '../questions.js';
import { discard, MEAL_JOBS, onItsWay, queue, tryAgain, unsent } from '../queue.js';
import { withJobs } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { loadRepertoire } from '../repertoire.js';
import { TROUBLE, troubleOf, troubleOnWay, troublesOf } from '../troubles.js';
import { unsentThumbnail } from '../unsent.js';
import { isWaiting as isNewVersion, loadNew } from '../version.js';
import { forMeal, saidAdvice, shortAdvice, shortVerdict } from '../verdict.js';
import { doubtfulWeights } from '../weight.js';
import { forgetWritten, lastWritten, setPortion, takeBack } from '../written.js';
import { capturing, continueDraft } from './capturing.js';
import { correctionOnWay, correctionState } from './correcting.js';
import { askTrouble, troubleRow } from './feeling.js';
import { recipeRows, recipesShape } from './recipe.js';

/** After this long the shown day is said to be an older one. */
const SLOW_MS = 3000;
/** What was only to be read: that the server forgets it later is no news. */
const READ_ONLY = ['table', 'recipe'];

/** `session` returns the present one; `signal` ends when the screen goes away. */
export function day({ date, session, signal }) {
  const { today, analyses } = session();
  let shown = diary.knownDay(date);
  /** Why the shown state is not fresh, if it is not. */
  let problem = null;

  const top = h('header', { class: 'day-top' });
  const strip = h('nav', { class: 'strip', 'aria-label': 'Poslední dny' });
  const list = h('div', { class: 'meals' });
  /** Over the bar, so that it does not move the meals. */
  const justWritten = h('div', { class: 'just-written', role: 'status' });
  const version = h('div', {});
  const weights = h('div', { role: 'status' });
  const offer = h('div', {});
  const element = h('div', { class: 'day' }, top, strip, version, weights, list, offer, justWritten, capturing(date, analyses.available));

  /** Questions without an answer and with one that was not looked at yet. */
  const asked = () => (date === today ? [...unsent('question'), ...questions.unseen().map((one) => ({ ...one, isJudged: holds(questions.readAt(one.id), today) }))] : []);
  /** Barcodes that were read and are not written yet: all of them today, and on the day they are meant for. */
  const scanned = () => scans().filter(({ moment }) => date === today || moment.date === date);
  const queuedRows = keeper((meal) => meal.key, (meal) => queuedRow(meal, today, meal.state === 'refused' && canMend(meal) ? mend : null));
  const entryRows = keeper(({ entry }) => entry.id, entryRow);

  let drawn = '';
  /** Leaves the screen alone when nothing changed: a tap may be just happening. */
  const draw = () => {
    const jobs = unsent(...MEAL_JOBS, 'takeback');
    // What waits in this phone belongs to the day too.
    const { day: present, left } = shown ? withJobs(shown, jobs) : { day: null, left: jobs };
    const elsewhere = date === today ? jobs.filter(({ kind, moment }) => kind !== 'takeback' && moment.date !== date) : [];
    const troubles = unsent('trouble').filter((job) => job.moment.date === date && (job.problem || job.slow));
    const foods = date === today ? unsent('food').filter(({ state, barcode, problem: why, slow }) => state === 'refused' || ((why || slow) && !isShown(barcode, jobs))) : [];
    const waiting = [...left.filter((job) => (job.kind === 'takeback' ? !READ_ONLY.includes(job.what.kind) && (job.problem || job.slow) : job.moment.date === date)), ...elsewhere, ...troubles, ...foods];
    // What each row says about its entry, also when it is only on its way.
    const entries = [...present?.entries ?? []].reverse().map((entry) => ({
      entry, limits: present.diet?.limits ?? null, upset: troubleOf(entry) !== null, unmarked: troubleOnWay(entry)?.state === 'refused', correction: correctionOnWay(entry),
    }));
    const shape = JSON.stringify([shown, entries.map(({ upset, unmarked, correction }) => [upset, unmarked, correction]), troubles.map(({ key, state, problem: why, slow }) => [key, state, why, slow]), foods.map(({ key, state, problem: why, slow, title: name }) => [key, state, why, slow, name]), isLosing(), problem, diary.lastDays(today), jobs.map(({ key, kind, state, problem: why, slow }) => [key, kind, state, why, slow]), asked().map(({ key, state, problem: why, slow, id, analysis, dishes, isJudged }) => [key, state, why, slow, id, analysis, dishes, isJudged]), scanned().map((scan) => [scan.key, scan.state, scan.problem, scan.slow, answerOf(scan), tableState(scan.barcode), scan.typed !== null]), date === today && recipesShape()]);
    if (shape === drawn) return;
    drawn = shape;
    fill(top,
      h('div', { class: 'day-title' },
        h('h1', {}, dayName(date, today), date >= addDays(today, -1) && h('small', {}, longDay(date))),
        date !== today && h('a', { class: 'button', href: '#/' }, 'Dnes'),
        h('a', { class: 'icon-button', href: '#/prehled', 'aria-label': 'Přehled' }, icon('chart')),
        h('a', { class: 'icon-button', href: '#/nastaveni', 'aria-label': 'Nastavení' }, icon('settings'))),
      problem && h('p', { class: 'stale', role: 'status' }, icon('missing'), h('span', {}, shown ? `${problem} Tohle je poslední známý stav.` : problem)),
      present && summary(present, { today: date === today, past: date < today }));
    drawStrip();
    const queued = waiting.map(({ key, kind, state, slow, tried, code, what, note = what?.note, dish = what?.dish, title: again = what?.title, problem: why, moment = what?.moment, source = null, barcode }) => ({
      key, kind, state, slow, tried, code, source: source?.item ? source : null, barcode, name: dish?.title ?? again ?? note, moment,
      problem: why ?? (state === 'waiting' && waiting.some((one) => one.kind === kind && one.state === 'sending') ? 'Čeká, až se odešle předchozí.' : null),
    })).reverse();
    const rows = queuedRows(queued);
    const [refused, going] = [true, false].map((which) => rows.filter((_, index) => (queued[index].state === 'refused') === which));
    const open = asked().map(askedRow);
    const reading = date === today ? recipeRows() : [];
    const undecided = scanned().map(scannedRow).reverse();
    fill(list,
      open.length > 0 && h('section', {}, h('h2', {}, 'Můžu tohle?'), h('ul', {}, open)),
      reading.length > 0 && h('section', {}, h('h2', {}, 'Nové recepty'), h('ul', {}, reading)),
      undecided.length > 0 && h('section', {}, h('h2', {}, 'Načtené kódy'), h('ul', {}, undecided)),
      refused.length > 0 && h('section', {}, h('h2', {}, 'Nezapsalo se'), h('ul', {}, refused)),
      going.length > 0 && h('section', {}, h('h2', {}, 'Čeká na odeslání'), h('ul', {}, going)),
      present && groups(present, entryRows(entries)),
      present && troublesOf(present).length > 0 && h('section', {}, h('h2', {}, TROUBLE), h('ul', {}, troublesOf(present).map((trouble) => troubleRow(trouble, changed)))),
      present && present.entries.length === 0 && rows.length === 0 && h('p', { class: 'empty' }, date === today ? 'Dnes ještě nic zapsaného.' : 'Ten den není nic zapsané.'));
  };

  /** What the server did not take goes back to where it came from. */
  const mend = async (job) => {
    if (job.kind === 'food') location.hash = `#/obal/${job.key}`;
    else if (job.kind === 'trouble') await askTrouble(job.moment.date, null, unsent('trouble').find(({ key }) => key === job.key));
    else if (job.kind !== 'meal') location.hash = mendAddress(job);
    else {
      await backToForm(job.key);
      continueDraft(analyses.available);
    }
  };
  /** Without the model there is no form for its photo. */
  const canMend = ({ kind }) => kind !== 'takeback' && (kind !== 'meal' || analyses.available);

  const undo = async () => {
    await takeBack();
    drawWritten();
    // A photo that was behind it is half written again.
    continueDraft(analyses.available);
  };
  const resize = async ({ title: what, weighs = null }) => {
    const factor = await askPortion('Kolik toho bylo?', { about: [h('strong', {}, what)], weighs });
    if (factor === null) return;
    if (!await setPortion(factor)) notice('Zrovna se to zapisuje, zkus to za chvilku.');
    else refresh();
    drawWritten();
  };
  let drawnWritten = '';
  const drawWritten = () => {
    const last = lastWritten();
    const here = last?.date === date ? last : null;
    const text = JSON.stringify(here);
    if (text === drawnWritten) return;
    drawnWritten = text;
    const isFromPot = here?.weighs !== undefined;
    fill(justWritten, here && h('div', { class: 'written' },
      h('p', {}, icon(here.thrown ? 'remove' : here.waits ? 'sending' : 'ok'), h('span', {}, h('strong', {}, here.thrown ? 'Zahozeno' : here.waits ? 'Zapíše se později' : 'Zapsáno'), ` ${here.title}${isFromPot ? `, ${portionName(here.factor)}` : ''}`)),
      h('span', { class: 'written-actions' },
        here.isMeal && h('button', { type: 'button', class: 'link', 'data-focus': 'written-portion', onclick: () => resize(here) }, isFromPot ? 'Jiné množství' : here.factor === null ? 'Porce' : portionName(here.factor)),
        h('button', { type: 'button', class: 'link', 'data-focus': 'written-undo', 'aria-label': `Vrátit: ${here.title}`, onclick: undo }, 'Vrátit'))));
  };

  const drawStrip = () => {
    const first = strip.childElementCount === 0;
    const from = strip.scrollLeft;
    fill(strip,
      h('button', { type: 'button', class: 'strip-older', 'data-focus': 'older', onclick: () => older(date) }, icon('calendar'), 'Starší'),
      diary.lastDays(today).map((one) => stripDay(one, date, today)));
    if (first) requestAnimationFrame(() => {
      const current = strip.querySelector('[aria-current]') ?? strip.firstElementChild;
      strip.scrollLeft = current.offsetLeft - strip.clientWidth + 2 * current.offsetWidth;
      if (date === today) strip.scrollLeft = strip.scrollWidth;
    });
    else strip.scrollLeft = from;
  };

  /** `reason` is what it was found for: without a change of it nobody is asked again. `at` is when that was read the last time. */
  let offered = { reason: '', meal: null, at: undefined };
  const isOffering = () => offered.meal !== null && holds(offered.at, today);
  const drawOffer = ({ meal } = offered) => fill(offer, isOffering() && h('p', { class: 'quiet-link' }, h('a', { class: 'button link', href: `#/co-si-dat/${meal}`, 'data-focus': 'offer' }, `Co si dát ${forMeal(meal)}`)));
  /** Looks after all else is shown, nothing waits for it. */
  const lookForOffer = async (at) => {
    // What is only in this phone the server cannot count.
    const isCounted = date === today && !problem && shown && onItsWay(...MEAL_JOBS).length === 0;
    const reason = isCounted ? JSON.stringify([now().time.slice(0, 2), shown.entries.map(({ id, meal, totals }) => [id, meal, totals])]) : '';
    const mine = reason === offered.reason ? offered : { reason, meal: null, at };
    const isKnown = mine === offered;
    offered = mine;
    mine.at = at;
    drawOffer();
    if (isKnown || !isCounted) return;
    try {
      const meal = await nextOffer(shown.entries.map((entry) => entry.meal));
      mine.meal = meal;
      if (mine === offered && !signal.aborted) drawOffer();
    } catch (error) {
      if (!(error instanceof ApiError)) throw error;
      // It is only an offer; the next look tries again.
      if (mine === offered) offered = { reason: '', meal: null, at: undefined };
    }
  };

  let isAllRead = true;
  const load = async () => {
    const at = Date.now();
    try {
      const slow = shown && setTimeout(() => {
        if (problem || signal.aborted) return;
        problem = 'Pomalý signál.';
        draw();
      }, SLOW_MS);
      const pending = questions.unseen().filter(questions.isWaiting).map(({ id }) => id);
      try {
        [shown] = await Promise.all([diary.loadDay(date, today), diary.loadLastDays(today), date === today && questions.loadUnseen()]);
        isAllRead = !(await Promise.all([followTables(), followRecipes()])).some(Boolean);
      } finally {
        clearTimeout(slow);
      }
      problem = null;
      const answered = questions.unseen().find((one) => pending.includes(one.id) && !questions.isWaiting(one));
      if (answered && !signal.aborted) announce(`Odpověď na dotaz: ${answerWords(answered, holds(questions.readAt(answered.id), today))}`);
    } catch (error) {
      if (!(error instanceof ApiError) || !error.passing) throw error;
      problem = error.unreachable ? 'Bez signálu.' : error.message;
    }
    if (!signal.aborted) {
      draw();
      lookForOffer(at);
    }
    if (problem) return 'offline';
    return !isAllRead || shown.entries.some(diary.isWaiting) || (date === today && questions.unseen().some(questions.isWaiting)) ? 'waiting' : 'settled';
  };
  const refresh = refreshing(load, signal);

  queue.addEventListener('change', () => { draw(); drawWritten(); drawWeights(); }, { signal });
  const redraw = () => { draw(); drawOffer(); };
  watchHolding(isOffering, { draw: redraw }, signal);
  watchHolding(() => questions.unseen().every(({ id }) => holds(questions.readAt(id), today)), { draw: redraw }, signal);
  signal.addEventListener('abort', () => { if (lastWritten()?.date === date) forgetWritten(); });
  const changed = () => {
    shown = diary.knownDay(date);
    draw();
    drawWritten();
    refresh();
  };
  queue.addEventListener('sent', changed, { signal });
  queue.addEventListener('gone', changed, { signal });

  const drawVersion = () => fill(version, isNewVersion() && h('p', { class: 'day-line new-version', role: 'status' }, 'Je tu nová verze',
    h('button', { type: 'button', class: 'link', onclick: () => { if (!loadNew()) notice('Teď to nejde, něco je ještě rozdělané. Zkus to za chvilku.'); } }, 'Načíst')));
  document.addEventListener('newversion', drawVersion, { signal });
  /** A weight that waited in the phone and needs a word of the person. */
  const drawWeights = () => {
    const asks = date === today ? doubtfulWeights() : [];
    const text = JSON.stringify(asks);
    if (text === weights.dataset.shape) return;
    weights.dataset.shape = text;
    fill(weights, asks.length > 0 && h('p', { class: 'day-line' }, asks.length === 1 && asks[0].kg !== null ? `Váha ${kilograms(asks[0].kg)} čeká na tvoje rozhodnutí` : 'Váha čeká na tvoje rozhodnutí',
      h('a', { class: 'button link', href: '#/prehled/vaha', 'data-focus': 'doubtful' }, 'Rozhodnout')));
  };

  draw();
  drawVersion();
  drawWeights();
  drawWritten();
  refresh();
  // For "Jinak" and for the energy; without a signal the last known ones stay.
  const unlessOffline = (error) => { if (!(error instanceof ApiError)) throw error; };
  meetPerson().then(() => { if (!signal.aborted) draw(); }).catch(unlessOffline);
  loadRepertoire().catch(unlessOffline);
  continueDraft(analyses.available);
  return element;
}

/** `when` is {today, past}. */
function summary(day, when) {
  const { missing } = day;
  const failed = day.entries.filter((entry) => entry.items.length === 0 && !diary.isWaiting(entry)).length;
  const partly = day.entries.filter((entry) => entry.items.length > 0 && entry.unknown?.length > 0).length;
  const incomplete = missing > 0 && h('p', { class: 'incomplete' }, icon('missing'), h('span', {}, missingWords(missing, failed, partly)));
  const energy = watched(day);
  return [
    day.diet ? fatLeft({ ...day.diet, missing }, when) : energy ? energyLeft(energy, day.totals, when) : energyFirst(day),
    day.diet && energy && energyLine(energy, when),
    incomplete,
    values(day, day.diet && !energy),
  ];
}

/** `failed` of the missing ones will not get their values without the person, `partly` have some of them. */
function missingWords(missing, failed, partly) {
  if (partly > 0) return missing === 1 ? 'V součtu chybí část jednoho jídla, ve skutečnosti je to víc.' : `V součtu ${plural(missing, 'není celé', 'nejsou celá', 'není celých')} ${missing < 5 ? 'jídla' : 'jídel'}, ve skutečnosti je to víc.`;
  if (missing === 1) return `V součtu chybí jedno jídlo. ${failed ? 'Samo se nedoplní, otevři ho.' : 'Ještě nemá hodnoty.'}`;
  const count = `V součtu chybí ${plural(missing, '', 'jídla', 'jídel')}.`;
  if (failed === 0) return `${count} Ještě nemají hodnoty.`;
  return `${count} ${failed === missing ? 'Sama' : 'Některá'} se ${failed === missing ? '' : 'sama '}nedoplní, otevři je.`;
}

/** What matters the most, readable at arm's length. */
function fatLeft(diet, when) {
  const { over, amount, text, bound } = balance(diet);
  const label = over
    ? `${when.today ? 'Dnes přes limit' : 'Přes limit'} ${bound}${amount >= 1 ? 'o' : ''}`
    : `${when.past ? 'Zbývalo' : 'Zbývá'} ${bound}`;
  return h('div', { class: `left ${over ? 'over' : ''}` },
    h('p', { class: 'left-amount' },
      h('span', { class: 'left-label' }, over && icon('avoid'), label.trim()),
      ' ',
      h('strong', {}, text.replace(/\D+$/, ''), h('span', {}, '\u00a0g tuku'))),
    butter(diet),
    h('p', { class: 'left-eaten' }, `Snědeno ${gramsOf(diet.eaten, diet.limits.day)}`));
}

function energyFirst({ totals, target }) {
  return h('div', { class: 'left' },
    h('p', { class: 'left-amount' },
      h('span', { class: 'left-label' }, 'Snědeno'),
      ' ',
      h('strong', {}, kcal(totals.kcal).replace(/\D+$/, ''), h('span', {}, '\u00a0kcal'))),
    target && h('p', { class: 'left-eaten' }, `Cíl je ${kcal(target.kcal)}`));
}

/** The same place without the diet, for who is losing weight. */
const energyLeft = (energy, totals, when) => h('div', { class: 'left' },
  h('div', { class: 'left-amount' }, energyLine(energy, when)),
  h('p', { class: 'left-eaten' }, `Snědeno ${kcal(totals.kcal)}`));

/** The rest of the values: `energy` first, or fat without the diet, or neither when both stand above. */
function values({ totals, target, diet }, energy) {
  const one = (label, name, write) => h('div', {},
    h('dt', {}, label),
    h('dd', {}, write(totals[name]), target && h('small', {}, outOf(write(target[name])))));
  return h('dl', { class: 'values' },
    energy && one('Energie', 'kcal', kcal),
    !diet && one('Tuky', 'fat', grams),
    one('Bílkoviny', 'protein', grams),
    one('Sacharidy', 'carbs', grams),
    one('Vláknina', 'fiber', grams));
}

function stripDay({ date, eaten, limit, missing }, shown, today) {
  const over = limit !== null && eaten > limit;
  const bar = h('span', { class: 'strip-bar' }, eaten !== null && h('i'));
  if (eaten !== null && limit !== null) bar.firstChild.style.height = `${Math.min(100, (eaten / limit) * 75)}%`;
  const said = eaten === null ? 'bez záznamu' : limit === null ? 'se záznamem'
    : `${gramsOf(eaten, limit)} tuku${over ? ', přes limit' : ''}${missing ? ', něco chybí' : ''}`;
  return h('a', {
    href: dayAddress(date),
    class: `${over ? 'over' : ''} ${limit === null ? 'plain' : ''}`,
    'aria-current': date === shown && 'date',
    'aria-label': `${dayName(date, today)}, ${said}`,
    'data-focus': date,
  },
  h('span', { class: 'strip-weekday' }, date === today ? 'dnes' : date > today ? 'zítra' : shortWeekday(date)),
  bar,
  h('span', { class: 'strip-number' }, dayOfMonth(date), missing > 0 && '?'));
}

/** The latest meal is the first one, right under the thumb after taking a photo. */
function groups(day, rows) {
  const entries = [...day.entries].reverse();
  const order = [...new Set(entries.map((entry) => entry.meal))];
  return order.map((meal) => {
    const inside = entries.filter((entry) => entry.meal === meal);
    // Not there yet for a meal that was added a moment ago.
    const sum = day.meals.find((one) => one.meal === meal);
    // Food of one kind may be more meals, and what is one the server knows: its
    // verdict has a part that fits just when there was too much. The limit
    // stands next to the sum only when both say the same.
    const over = sum?.verdict ? sum.verdict.portion !== null : null;
    const limit = day.diet && over === (sum?.fat_high > day.diet.limits.meal) ? day.diet.limits.meal : null;
    return h('section', {},
      h('h2', {}, mealName(meal),
        sum && inside.some((entry) => entry.items.length > 0) && day.diet && h('small', { class: over ? 'over' : '' },
          `${sum.missing > 0 ? 'zatím ' : ''}${limit === null ? grams(sum.fat_high) : gramsOf(sum.fat_high, limit)} tuku`)),
      h('ul', {}, entries.map((entry, index) => entry.meal === meal && rows[index])));
  });
}

/** The number at the side is what the day is about: fat, or energy without the diet. */
function entryRow({ entry, limits, upset, unmarked, correction }) {
  const { analysis } = entry;
  const waiting = diary.isWaiting(entry);
  const known = entry.items.length > 0;
  return h('li', {}, h('a', { class: 'meal', href: `#/zaznam/${entry.date}/${entry.id}`, 'data-focus': `entry-${entry.id}` },
    thumbnail(entry),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, title(entry)),
      waiting && status('waiting', correctionState(entry) ? 'Opravuje se' : known ? 'Počítá se znovu' : 'Čeká se na hodnoty'),
      correction && status('sending', correction),
      analysis?.state === 'failed' && status('missing', correctionState(entry) ? 'Oprava se nepovedla' : known ? 'Nový rozbor se nepovedl' : `Bez hodnot, čeká na tebe. ${analysis.failure.message}`),
      !waiting && entry.verdict && shortVerdict(entry),
      !waiting && known && entry.unknown?.length > 0 && status('missing', 'Něco v\u00a0tom není započítané'),
      upset && (unmarked ? status('missing', 'Potíže se nezapsaly, otevři jídlo') : status('feeling', 'Nesedlo mi to')),
      analysis?.question && !waiting && h('span', { class: 'meal-question' }, 'Jedna otázka na upřesnění')),
    h('span', { class: 'meal-side' },
      h('strong', {}, known && entry.unknown?.length > 0 && h('span', { class: 'visually-hidden' }, 'nejméně '), known ? (limits ? grams(entry.totals.fat_high, limits.meal) : kcal(entry.totals.kcal)) : '?',
        (limits || !known) && h('span', { class: 'visually-hidden' }, known ? ' tuku' : ' hodnoty chybí')),
      h('time', {}, clock(entry.time)))));
}

/** Does a scan or one of the `jobs` say that this product waits? */
const isShown = (barcode, jobs) => scans().some((scan) => scan.barcode === barcode) || jobs.some(({ source }) => source?.item?.code === barcode);

/** A meal that the server does not have yet, or the values of a product. */
function queuedRow({ key, kind, source, barcode, state, slow, tried, name, problem, code, moment }, today, mend) {
  const remove = async () => {
    if (await confirmed(kind === 'trouble' ? 'Smazat potíže?' : kind === 'food' ? 'Smazat hodnoty z\u00a0obalu?' : 'Smazat jídlo?', tried && state !== 'refused' ? 'Možná už na server dorazilo, pak se smaže i tam.' : 'Ještě není na serveru, takže se nedá vrátit.', 'Smazat', 'Nechat')) await discard(key);
  };
  const back = kind === 'takeback';
  const present = state !== 'sending' ? (problem ?? 'Čeká na odeslání') : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se';
  return h('li', { class: 'meal queued' },
    unsentThumbnail(unsent(...MEAL_JOBS).find((job) => job.key === key) ?? { key, barcode }),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, brief(name) || 'Jídlo z fotky'),
      kind === 'food' && h('span', { class: 'dish-fat' }, 'Hodnoty z\u00a0obalu do vlastních potravin'),
      state === 'refused' ? status('avoid', problem) : status('sending', back ? 'Smaže se, až bude signál' : present),
      (state !== 'sending' || slow) && h('span', { class: 'actions' },
        // Sent once more as it is it would be refused again.
        mend ? h('button', { type: 'button', onclick: () => mend({ key, kind, source, moment }) }, code === 'other_product' ? 'Ukázat výrobek' : 'Upravit')
          : (state === 'refused' || problem || slow) && h('button', { type: 'button', onclick: () => tryAgain(key) }, back ? 'Zkusit teď' : state === 'waiting' ? 'Odeslat teď' : 'Zkusit znovu'),
        !back && h('button', { type: 'button', class: 'link', onclick: remove }, 'Smazat'))),
    h('span', { class: 'meal-side' },
      moment && h('time', {}, clock(moment.time)),
      moment && moment.date !== today && h('span', {}, shortDay(moment.date))));
}

/** The answer in one line; of a menu the dish that suits best. */
function answerLine({ dishes, isJudged }) {
  const [best] = dishes;
  const line = best.verdict && isJudged ? shortAdvice(best) : h('span', { class: 'dish-fat' }, `${kcal(best.totals.kcal)}, ${fatRange(best.totals)} tuku`);
  // Which one suits best may have changed too.
  return dishes.length > 1 ? [h('span', { class: 'meal-best' }, isJudged ? `Nejlíp ${best.title}` : best.title), line] : line;
}
const answerWords = ({ analysis, dishes }, isJudged) => (dishes.length === 0 ? `bez odpovědi. ${analysis.failure?.message ?? ''}`
  : dishes[0].verdict && isJudged ? `${dishes[0].title}: ${saidAdvice(dishes[0])}` : dishes[0].title);

/** A question of this phone: a job of the queue, or what the server knows about it. */
function askedRow({ id, key, state, problem, slow, note, small, analysis, dishes, created, isJudged }) {
  const sent = id !== undefined;
  const { time } = momentOf(sent ? questions.askedAt({ id, created }) : created);
  return h('li', {}, h('a', { class: 'meal', href: `#/dotaz/${id ?? key}`, 'data-focus': `question-${id ?? key}` },
    sent ? thumbnail({ analysis }) : unsentThumbnail({ key, small }),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, sent ? questionTitle({ analysis, dishes }) : brief(note) || 'Dotaz z fotky'),
      !sent && status(state === 'refused' ? 'avoid' : 'sending', state !== 'sending' ? (problem ?? 'Čeká na odeslání') : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se'),
      sent && questions.isWaiting({ analysis }) && status('waiting', 'Zjišťuje se'),
      sent && analysis.state === 'failed' && status('missing', 'Nepovedlo se'),
      sent && analysis.state === 'done' && dishes.length > 0 && answerLine({ dishes, isJudged })),
    h('span', { class: 'meal-side' }, h('time', {}, clock(time)))));
}

/** A barcode that waits for a signal, or for the person to say how much of it. */
/** What is said about the photo of its table. */
const TABLE = { waiting: 'Fotka tabulky čeká na signál', reading: 'Čte se tabulka', failed: 'Tabulku se nepodařilo přečíst' };
function scannedRow(job) {
  const { key, state, problem, slow, created, typed } = job;
  const answer = answerOf(job);
  const table = tableState(job.barcode);
  // Whether it is all right depends on what is eaten until then, so that is not said here.
  return h('li', {}, h('a', { class: 'meal', href: `#/kod/${key}${typed ? '/obal' : ''}`, 'data-focus': `scan-${key}` },
    unsentThumbnail(job),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, scanName(job)),
      table && table.state !== 'read' ? status(table.state === 'failed' ? 'missing' : 'sending', TABLE[table.state])
        : state === 'refused' ? status('avoid', problem)
        : !answer ? status('sending', problem ? 'Čeká na signál, zjistí se samo' : slow ? 'Hledá se dlouho' : 'Hledá se')
          : status('missing', typed ? 'Rozepsané hodnoty z obalu' : answer.message ?? (answer.unchecked ? 'Tabulka je přečtená, zkontroluj ji' : 'Ještě nezapsané, vyber, kolik'))),
    h('span', { class: 'meal-side' }, h('time', {}, clock(momentOf(created).time)))));
}

/** The way to the days that the strip does not have. */
const older = (date) => sheet('Který den?', (close) => {
  const day = h('input', { type: 'date', id: 'older-day', value: date, required: true, min: '2000-01-01', max: addDays(now().date, 1) });
  return [
    form({ button: 'Ukázat', onsubmit: () => { close(); location.hash = dayAddress(day.value); } }, field('Den', day)),
    h('button', { type: 'button', class: 'link', onclick: close }, 'Zavřít'),
  ];
});
