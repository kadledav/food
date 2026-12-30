// The home screen: what is left of the day, the last days, the meals.

import { dayAsLeft, fatWords } from '../added-fat.js';
import { dayAddress } from '../address.js';
import { tellRefused } from '../allowed.js';
import { ApiError } from '../api.js';
import * as diary from '../diary.js';
import { energyLine, watched } from '../energy.js';
import { holds, uncountedWords, watchHolding, withUncounted } from '../holding.js';
import { answerOf, scanName, scans } from '../scans.js';
import { followRecipes } from '../recipes.js';
import { standing } from '../standing.js';
import { followTables, tableState } from '../tables.js';
import { announce, cancel, confirmed, fill, h, icon, keeper, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { backToForm, mendAddress } from '../mending.js';
import { brief, addDays, clock, dayName, dayTitle, dayOfMonth, grams, gramsLeft, gramsOf, kcal, kilograms, longDay, mealName, momentOf, named, now, outOf, plural, shortDay, shortWeekday } from '../format.js';
import { askPortion, balance, butter, failureWords, mostFat, questionTitle, status, thumbnail, title, unansweredWords } from '../parts.js';
import { isLosing, meetPerson, person } from '../person.js';
import { helpingName, portionName } from '../portion.js';
import { nextOffer } from '../offering.js';
import * as questions from '../questions.js';
import { discard, isHeld, keepEntry, MEAL_JOBS, onItsWay, queue, tryAgain, unsent } from '../queue.js';
import { COUNTED, sumOf } from '../nutrients.js';
import { nutritionTable } from '../nutrition-table.js';
import { withJobs } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { loadRepertoire } from '../repertoire.js';
import { untouched } from '../touch.js';
import { TROUBLE, troubleOf, troubleOnWay, troublesOf } from '../troubles.js';
import { unsentThumbnail } from '../unsent.js';
import { isWaiting as isNewVersion, loadNew } from '../version.js';
import { forMeal, onMeal, saidAdvice, shortAdvice, shortVerdict } from '../verdict.js';
import { doubtfulWeights } from '../weight.js';
import { kindAt } from '../when.js';
import { forgetCaptured, forgetWritten, isJustCaptured, isNotedSince, lastWritten, productIn, setPortion, takeBack } from '../written.js';
import { capturing, continueDraft } from './capturing.js';
import { productInstead } from './instead.js';
import { askNote, noteIn, noteOnWay, undoEntry, undoJob } from './noting.js';
import { correctionOnWay, correctionState } from './correcting.js';
import { askTrouble, callOnDay, troubleRow, troubleWords } from './feeling.js';
import { foldedCall, noteBack, noteSeen, noteShown, wholeCall } from './calling.js';
import { recipeRows, recipesShape } from './recipe.js';
import { uncountedHere } from './uncounted.js';
import { usualRow } from './usual.js';

/** After this long the shown day is said to be an older one. */
const SLOW_MS = 3000;
/** Between a meal and what stands over the page under it. */
const GAP = 8;
/** What was only to be read: that the server forgets it later is no news. */
const READ_ONLY = ['table', 'recipe'];

/** `session` returns the present one; `signal` ends when the screen goes away. */
export function day({ date, session, signal }) {
  const { today, analyses } = session();
  let shown = diary.knownDay(date);
  /** Why the shown state is not fresh, if it is not. */
  let problem = null;
  const told = standing();

  const top = h('header', { class: 'day-top' });
  const strip = h('nav', { class: 'strip', 'aria-label': 'Poslední dny' });
  const list = h('div', { class: 'meals' });
  /** Not in the list, which is filled anew: a tap that is just happening would be lost. */
  const nutrition = h('div', { class: 'under-meals' });
  /** Over the bar, so that it does not move the meals. */
  const justWritten = h('div', { class: 'just-written', role: 'status' });
  const version = h('div', {});
  const weights = h('div', { role: 'status' });
  /** The usual meal of this time, before those that are written already: else nobody would see it in the evening. */
  const usual = h('div', {});
  const offer = h('div', {});
  const help = h('div', { class: 'help' });
  const bar = capturing(date, analyses);
  bar.prepend(told.element);
  const element = h('div', { class: 'day' }, top, strip, version, weights, help, usual, list, nutrition, offer, justWritten, bar);

  /** Questions without an answer and with one that was not looked at yet. */
  const asked = () => (date === today ? [...unsent('question'), ...questions.unseen().map((one) => ({ ...one, isJudged: holds(questions.readAt(one.id), today), isOff: analyses.isOff }))] : []);
  /** Barcodes that were read and are not written yet: all of them today, and on the day they are meant for. */
  const scanned = () => scans().filter(({ moment }) => date === today || moment.date === date);
  const queuedRows = keeper((meal) => meal.key, (meal) => queuedRow(meal, today, meal.state === 'refused' && canMend(meal) ? mend : null));
  const entryRows = keeper(({ entry }) => entry.id, entryRow);
  /** Meals that wait in this phone, among the others where they are going to be. */
  const countedRows = keeper(({ key }) => key, countedRow);
  /** Meals that were just deleted, where they stood: there the way back covers nothing and nothing moves. */
  const deletedRows = keeper(({ key }) => key, deletedRow);

  /** When the server said what may be eaten now; without a signal it is only the last known state. */
  let readAt;
  const isRoomKnown = () => date === today && !problem && holds(readAt, today);

  /** What the day says about calling for help, as `callingState`, and whether a tap has opened all of it. */
  let calling = null;
  let isCallOpen = false;
  /** Once the whole of it was here, something else goes before it: one line is enough. */
  const foldCall = () => {
    noteSeen();
    isCallOpen = false;
  };

  let drawnHelp = null;
  /** The same box stays: who is tapping a number must not lose it. */
  const drawHelp = () => {
    const look = calling && (!calling.isFolded || isCallOpen ? 'whole' : 'folded');
    if (look === drawnHelp) return;
    drawnHelp = look;
    fill(help, look && (look === 'whole' ? wholeCall() : foldedCall(() => { isCallOpen = true; draw(); })));
  };

  const nourished = nutritionOf(nutrition);
  let drawn = '';
  /** Leaves the screen alone when nothing changed: a tap may be just happening. */
  const draw = () => {
    const jobs = unsent(...MEAL_JOBS, 'takeback');
    // What waits in this phone belongs to the day too.
    const { day: present, left, partly = 0, totals = [] } = shown ? withJobs(dayAsLeft(shown), jobs) : { day: null, left: jobs };
    const elsewhere = date === today ? jobs.filter(({ kind, moment }) => kind !== 'takeback' && moment.date !== date) : [];
    const troubles = unsent('trouble').filter((job) => job.moment.date === date && (job.problem || job.slow));
    const foods = date === today ? unsent('food').filter(({ state, barcode, problem: why, slow }) => state === 'refused' || ((why || slow) && !isShown(barcode, jobs))) : [];
    const waiting = [...left.filter((job) => (job.kind === 'takeback' ? !READ_ONLY.includes(job.what.kind) && !isHeld(job) && (job.problem || job.slow) : job.moment.date === date)), ...elsewhere, ...troubles, ...foods];
    const uncounted = uncountedWords(date);
    // What each row says about its entry, also when it is only on its way.
    const entries = [...present?.entries ?? []].reverse().map((entry) => ({
      entry, limits: present.diet?.limits ?? null, upset: troubleOf(entry) !== null, unmarked: troubleOnWay(entry)?.state === 'refused', correction: correctionOnWay(entry), fat: fatWords(entry), note: wordsOnWay(entry), isJust: isJustCaptured(entry.id), isNoted: isNotedSince(entry.id), product: productIn(entry), isPartial: uncounted !== null, isOff: analyses.isOff,
    }));
    for (const { entry } of entries) tellRefused('entry', entry);
    calling = callOnDay(date, present, today);
    noteShown(calling);
    /** Nothing was ever eaten here, nor said what to watch. */
    const isFirst = () => date === today && person()?.profile.goal === null && present?.entries.length === 0 && diary.lastDays(today).every(({ eaten, missing }) => eaten === null && missing === 0);
    const isPlaced = (job) => Boolean(present) && job.kind === 'meal' && job.state !== 'refused' && job.moment.date === date;
    const placed = waiting.filter(isPlaced).map(({ key, note, moment, problem: why, slow }) => ({ key, note, moment, problem: why, slow, product: productIn({ key }) }));
    const deleted = left.filter((job) => job.kind === 'takeback' && isHeld(job) && job.what.moment?.date === date).map(({ key, what: { title: name, moment } }) => ({ key, name, moment }));
    const alone = present ? troublesOf(present) : [];
    const shape = JSON.stringify([shown, uncounted, alone.map(({ id }) => id), calling, isCallOpen, isRoomKnown(), placed, deleted, entries.map(({ entry, upset, unmarked, correction, fat, note, isJust, isNoted, product }) => [entry.added_fat, upset, unmarked, correction, fat, note, isJust, isNoted, product]), troubles.map(({ key, state, problem: why, slow, about }) => [key, state, why, slow, about]), foods.map(({ key, state, problem: why, slow, title: name }) => [key, state, why, slow, name]), isLosing(), problem, diary.lastDays(today), jobs.map(({ key, kind, state, problem: why, slow }) => [key, kind, state, why, slow]), asked().map(({ key, state, problem: why, slow, id, analysis, dishes, nothing_left: spent, isJudged }) => [key, state, why, slow, id, analysis, dishes, spent, isJudged]), scanned().map((scan) => [scan.key, scan.state, scan.problem, scan.slow, answerOf(scan), tableState(scan.barcode), scan.typed !== null]), date === today && recipesShape(), isFirst()]);
    if (shape === drawn) return;
    drawn = shape;
    told.say(problem && (shown ? `${problem} Tohle je poslední známý stav.` : problem));
    // Without a signal less is said here, but the meals below stay where they are.
    top.style.minHeight = problem && present ? `${top.getBoundingClientRect().height}px` : '';
    fill(top,
      h('div', { class: 'day-title' },
        h('h1', {}, dayTitle(date, today), date >= addDays(today, -1) && h('small', {}, longDay(date))),
        date !== today && h('a', { class: 'button', href: '#/' }, 'Dnes'),
        h('a', { class: 'icon-button', href: '#/prehled', 'aria-label': 'Přehled' }, icon('chart')),
        h('a', { class: 'icon-button', href: '#/nastaveni', 'aria-label': 'Nastavení' }, icon('settings'))),
      present && summary(present, { today: date === today, past: date < today, now: isRoomKnown() ? roomNow(present, uncounted !== null) : null, partly }),
      uncounted && uncountedHere(uncounted));
    drawStrip();
    const queued = waiting.filter((job) => !isPlaced(job)).map(({ key, kind, state, slow, tried, code, what, note = what?.note, dish = what?.dish, title: again = what?.title, problem: why, moment = what?.moment, source = null, barcode, about = null }) => ({
      key, kind, state, slow, tried, code, source: source?.item ? source : null, barcode, name: dish?.title ?? again ?? note, moment, said: about && troubleWords({ hours: null, ...about }),
      problem: why ?? (state === 'waiting' && waiting.some((one) => one.kind === kind && one.state === 'sending') ? 'Čeká, až se odešle předchozí.' : null),
    })).reverse();
    const rows = queuedRows(queued);
    const [refused, going] = [true, false].map((which) => rows.filter((_, index) => (queued[index].state === 'refused') === which));
    const open = asked().map(askedRow);
    const reading = date === today ? recipeRows() : [];
    const undecided = scanned().map(scannedRow).reverse();
    drawHelp();
    nourished(present, totals, uncounted);
    fill(list,
      open.length > 0 && h('section', {}, h('h2', {}, 'Můžu tohle?'), h('ul', {}, open)),
      reading.length > 0 && h('section', {}, h('h2', {}, 'Nové recepty'), h('ul', {}, reading)),
      undecided.length > 0 && h('section', {}, h('h2', {}, 'Načtené kódy'), h('ul', {}, undecided)),
      refused.length > 0 && h('section', {}, h('h2', {}, 'Nezapsalo se'), h('ul', {}, refused)),
      going.length > 0 && h('section', {}, h('h2', {}, 'Čeká na odeslání'), h('ul', {}, going)),
      present && groups(present, entryRows(entries), countedRows(placed).map((row, index) => ({ ...placed[index].moment, row })), deletedRows(deleted).map((row, index) => ({ ...deleted[index].moment, row }))),
      alone.length > 0 && h('section', {}, h('h2', {}, TROUBLE), h('ul', {}, alone.map((trouble) => troubleRow(trouble, changed)))),
      present && present.entries.length === 0 && rows.length + placed.length + deleted.length === 0 && h('p', { class: 'empty' }, date === today ? 'Dnes ještě nic zapsaného.' : 'Ten den není nic zapsané.'),
      isFirst() && h('a', { class: 'button', href: '#/cil' }, 'Nastavit cíl'));
  };

  /** What the server did not take goes back to where it came from. */
  const mend = async (job) => {
    if (job.kind === 'food') location.hash = `#/obal/${job.key}`;
    else if (job.kind === 'trouble') await askTrouble(null, unsent('trouble').find(({ key }) => key === job.key));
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
    const amountOf = ({ factor, weighs }) => (isFromPot ? helpingName(factor, weighs, true) : [null, 1].includes(factor) ? '' : portionName(factor));
    fill(justWritten, here && h('div', { class: 'written' },
      h('p', {}, icon(here.thrown ? 'remove' : here.waits ? 'sending' : 'ok'), h('span', {}, h('strong', {}, here.thrown ? 'Zahozeno' : here.waits ? 'Zapíše se později' : 'Zapsáno'), ` ${[here.title, amountOf(here)].filter(Boolean).join(', ')}`)),
      h('span', { class: 'written-actions' },
        here.isMeal && h('button', { type: 'button', class: 'link', 'data-focus': 'written-portion', onclick: () => resize(here) }, isFromPot ? 'Jiné množství' : 'Změnit porci'),
        h('button', { type: 'button', class: 'link', 'data-focus': 'written-undo', 'aria-label': `Vrátit: ${here.title}`, onclick: undo }, 'Vrátit'))));
  };

  /** Has the person moved the page since the last meal was written? Then it stays where it is. */
  let moved = null;
  for (const type of ['pointerdown', 'wheel', 'keydown']) addEventListener(type, () => { moved = lastWritten()?.key ?? null; }, { signal, passive: true });
  /** What was just written must be seen whole, also how it suits, which comes later: the line about it may stand over it. */
  const uncover = () => requestAnimationFrame(() => {
    const last = lastWritten();
    const row = last?.entry && last.date === date && last.key !== moved && list.querySelector(`[data-focus="entry-${last.entry.id}"]`);
    const line = justWritten.firstElementChild;
    if (signal.aborted || !row || !line) return;
    const [{ top, bottom }, { top: edge }] = [row, line].map((one) => one.getBoundingClientRect());
    if (bottom > edge && top < innerHeight) scrollBy({ top: Math.min(bottom - edge + GAP, top), behavior: 'instant' });
  });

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
  const asUsual = usualRow(date, () => drawOffer(), signal);
  /** Nobody can be about to tap a meal yet: the screen has just come. Later the row comes under the meals, so that they do not move. */
  let isFirstLook = true;
  /** One of them only. */
  const drawOffer = ({ meal } = offered) => {
    const element = asUsual(shown, problem !== null);
    const isAbove = element && (isFirstLook || usual.childElementCount > 0 || !list.querySelector('a, button'));
    fill(usual, isAbove && element);
    fill(offer, element ? !isAbove && element : isOffering() && h('p', { class: 'quiet-link' }, h('a', { class: 'button link', href: `#/co-si-dat/${meal}`, 'data-focus': 'offer' }, `Co si dát ${forMeal(meal)}`)));
  };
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
      let isWaiting = true;
      const slow = shown && setTimeout(async () => {
        await untouched();
        if (!isWaiting || problem || signal.aborted) return;
        problem = 'Pomalý signál.';
        draw();
      }, SLOW_MS);
      const pending = questions.unseen().filter(questions.isWaiting).map(({ id }) => id);
      try {
        [shown] = await Promise.all([diary.loadDay(date, today), diary.loadLastDays(today), date === today && questions.loadUnseen()]);
        isAllRead = !(await Promise.all([followTables(), followRecipes()])).some(Boolean);
      } finally {
        isWaiting = false;
        clearTimeout(slow);
      }
      problem = null;
      readAt = at;
      const answered = questions.unseen().find((one) => pending.includes(one.id) && !questions.isWaiting(one));
      if (answered && !signal.aborted) announce(`Odpověď na dotaz: ${answerWords({ ...answered, isOff: analyses.isOff }, holds(questions.readAt(answered.id), today))}`);
    } catch (error) {
      if (!(error instanceof ApiError) || !error.passing) throw error;
      problem = error.unreachable ? 'Bez signálu.' : error.message;
    }
    await untouched();
    if (!signal.aborted) {
      draw();
      uncover();
      lookForOffer(at);
    }
    if (problem) return 'offline';
    return !isAllRead || shown.entries.some(diary.isWaiting) || (date === today && questions.unseen().some(questions.isWaiting)) ? 'waiting' : 'settled';
  };
  const refresh = refreshing(load, signal);

  queue.addEventListener('change', () => { draw(); drawWritten(); drawWeights(); }, { signal });
  const redraw = () => { draw(); drawOffer(); };
  watchHolding(isOffering, { draw: redraw }, signal);
  watchHolding(isRoomKnown, { draw }, signal);
  watchHolding(() => questions.unseen().every(({ id }) => holds(questions.readAt(id), today)), { draw: redraw }, signal);
  queue.addEventListener('handed', ({ detail: { job } }) => { if (MEAL_JOBS.includes(job.kind)) foldCall(); }, { signal });
  document.addEventListener('visibilitychange', () => { if (document.hidden) { foldCall(); draw(); }
    else {
      noteBack();
      // At once by what is known here, before anybody can tap.
      isFirstLook = true;
      drawOffer();
      isFirstLook = false;
    } }, { signal });
  signal.addEventListener('abort', () => { foldCall(); noteShown(null); });
  signal.addEventListener('abort', () => { if (lastWritten()?.date === date) forgetWritten(); forgetCaptured(); });
  const changed = () => {
    shown = diary.knownDay(date);
    draw();
    drawWritten();
    uncover();
    refresh();
  };
  queue.addEventListener('sent', changed, { signal });
  for (const type of ['gone', 'spared']) queue.addEventListener(type, changed, { signal });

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
  drawOffer();
  isFirstLook = false;
  refresh();
  // For "Jinak" and for the energy; without a signal the last known ones stay.
  const unlessOffline = (error) => { if (!(error instanceof ApiError)) throw error; };
  meetPerson().then(() => { if (!signal.aborted) draw(); }).catch(unlessOffline);
  loadRepertoire().then(() => { if (!signal.aborted) drawOffer(); }).catch(unlessOffline);
  continueDraft(analyses.available);
  return element;
}

/**
 * The most that still fits the present meal, null when there is nothing to
 * say: also when nobody knows the values of something eaten at it, or
 * something of the day is not counted (`isPartial`).
 */
function roomNow({ now: room, meals }, isPartial) {
  if (!room) return null;
  // Nothing is left whatever is missing in the sum.
  if (room.left < 1) return room;
  return isPartial || meals.some(({ meal, missing }) => meal === room.meal && missing > 0) ? null : room;
}

/** `when` is {today, past, now, partly}, `now` as in the day, `partly` as from `withJobs`. */
function summary(day, when) {
  const { missing } = day;
  // What was refused is in no sum either, but no values of it are coming.
  const known = withUncounted(day, day.date);
  const failed = day.entries.filter((entry) => entry.items.length === 0 && !diary.isWaiting(entry));
  const partly = day.entries.filter((entry) => entry.items.length > 0 && entry.unknown?.length > 0).length + when.partly;
  const lacking = [...failed.map(emptyMeal), partly > 0 && h('p', { class: 'incomplete' }, icon('missing'), h('span', {}, partlyWords(partly)))];
  const energy = watched(known);
  const counting = countingWords(missing - failed.length - partly);
  return [
    day.diet ? fatLeft(known.diet, when, counting) : energy ? energyLeft(energy, day.totals, when, counting) : energyFirst(day, counting),
    day.diet && energy && energyLine(energy, when),
    lacking,
    values(day, day.diet && !energy),
  ];
}

/** A meal that will not get its values without the person, with the way to them. */
const emptyMeal = (entry) => h('a', { class: 'incomplete', href: `#/zaznam/${entry.date}/${entry.id}`, 'data-focus': `fill-${entry.id}` }, icon('missing'),
  h('span', {}, `${named(title(entry))} nemá hodnoty. `, h('strong', {}, 'Doplnit')));
/** Meals with something in them that nobody knows the values of. */
const partlyWords = (count) => (count === 1 ? 'V součtu chybí část jednoho jídla, ve skutečnosti je to víc.' : `V součtu ${plural(count, 'není celé', 'nejsou celá', 'není celých')} ${count < 5 ? 'jídla' : 'jídel'}, ve skutečnosti je to víc.`);
/** Meals whose values are just coming: a part of the line about what was eaten, so that nothing moves. */
const countingWords = (count) => (count === 0 ? '' : count === 1 ? 'jedno jídlo se ještě počítá'
  : `${plural(count, '', 'jídla', 'jídel')} se ještě ${count < 5 ? 'počítají' : 'počítá'}`);

/** What matters the most, readable at arm's length. */
function fatLeft(diet, when, counting) {
  const { over, amount, text, bound } = balance(diet);
  const label = over
    ? `${when.today ? 'Dnes přes limit' : 'Přes limit'} ${bound}${amount >= 1 || bound ? 'o' : ''}`
    : `${when.past ? 'Zbývalo' : 'Zbývá'} ${bound}`;
  return h('div', { class: `left ${over ? 'over' : ''}` },
    h('div', { class: 'left-head' },
      h('p', { class: 'left-amount' },
        h('span', { class: 'left-label' }, over && icon('avoid'), label.trim()),
        ' ',
        h('strong', {}, text.replace(/\D+$/, ''), h('span', {}, '\u00a0g tuku'))),
      when.now && (when.now.left >= 1 ? h('p', { class: 'left-now' }, 'teď nejvýš ', h('strong', {}, gramsLeft(when.now.left)), ` ${onMeal(when.now.meal)}`)
        : !over && amount >= 1 && h('p', { class: 'left-now' }, `${onMeal(when.now.meal)} už nic`))),
    butter(diet),
    h('p', { class: 'left-eaten' }, [`Snědeno ${gramsOf(diet.eaten, diet.limits.day)}`, counting].filter(Boolean).join(', ')));
}

function energyFirst({ totals, target }, counting) {
  return h('div', { class: 'left' },
    h('p', { class: 'left-amount' },
      h('span', { class: 'left-label' }, 'Snědeno'),
      ' ',
      h('strong', {}, kcal(totals.kcal).replace(/\D+$/, ''), h('span', {}, '\u00a0kcal'))),
    (target || counting) && h('p', { class: 'left-eaten' }, target ? [`Cíl je ${kcal(target.kcal)}`, counting].filter(Boolean).join(', ') : counting[0].toUpperCase() + counting.slice(1)));
}

/** The same place without the diet, for who is losing weight. */
const energyLeft = (energy, totals, when, counting) => h('div', { class: 'left' },
  h('div', { class: 'left-amount' }, energyLine(energy, when)),
  h('p', { class: 'left-eaten' }, [`Snědeno ${kcal(totals.kcal)}`, counting].filter(Boolean).join(', ')));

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

/**
 * All that a label would say about the day, for who wants it: folded, under the
 * meals. The same box stays in `place`, so that it is open until it is closed.
 * Returns what draws it: `waiting` are the values of what the day only counts in, `uncounted`
 * as from `uncountedWords`.
 */
function nutritionOf(place) {
  const table = h('div', {});
  const element = h('details', { class: 'day-nutrition' }, h('summary', {}, h('h2', {}, 'Výživové hodnoty dne')), table);
  return (present, waiting, uncounted) => {
    const { entries = [], missing, diet, totals } = present ?? {};
    const eaten = [...entries.filter(({ items }) => items.length > 0).map((entry) => entry.totals), ...waiting];
    if (eaten.length === 0) {
      fill(place);
      return;
    }
    // What is counted with is the number of the head of the day; it does not have the rest.
    const values = sumOf(eaten);
    for (const name of COUNTED) if (values[name] !== null) values[name] = totals[name];
    fill(table, nutritionTable([{ name: 'Celkem', values, limit: diet?.limits.day }], { isPartly: missing > 0 || uncounted?.isMeal }),
      uncounted && uncountedHere(uncounted),
      h('p', { class: 'hint' }, 'Hodnoty jsou odhad.'));
    if (element.parentNode !== place) fill(place, element);
  };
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
  h('span', { class: 'strip-weekday' }, date === today ? 'dnes' : date === addDays(today, 1) ? 'zítra' : shortWeekday(date)),
  bar,
  h('span', { class: 'strip-number' }, dayOfMonth(date), missing > 0 && '?'));
}

/**
 * The latest meal is the first one, right under the thumb after taking a photo.
 * `waiting` are the meals that only this phone has, `deleted` those that can
 * still be brought back: {time, meal, row}.
 */
function groups(day, rows, waiting, deleted) {
  const entries = [...day.entries].reverse();
  const list = [
    // The server gives them the same place, so that they do not jump on the way.
    ...[...waiting, ...deleted].map(({ time, meal, row }) => ({ time, meal: meal || kindAt(time), row })).reverse(),
    ...entries.map(({ time, meal }, index) => ({ time, meal, row: rows[index] })),
  ].sort((a, b) => b.time.localeCompare(a.time));
  const order = [...new Set(list.map(({ meal }) => meal))];
  return order.map((meal) => {
    const inside = entries.filter((entry) => entry.meal === meal);
    const isWhole = !waiting.some((one) => (one.meal || kindAt(one.time)) === meal);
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
          `${sum.missing > 0 || !isWhole ? 'zatím ' : ''}${limit === null ? grams(sum.fat_high) : gramsOf(sum.fat_high, limit)} tuku`)),
      h('ul', {}, list.map((one) => one.meal === meal && one.row)));
  });
}

/** The note that is on its way to an entry: {key, text, problem, isRefused}, null without one. */
function wordsOnWay(entry) {
  const job = noteOnWay(entry);
  return job && { key: job.key, text: job.note, problem: job.problem, isRefused: job.state === 'refused' };
}

/**
 * A meal whose values are being found out. It looks the same from the tap on:
 * in the phone, on the way, waiting for the model and during its work.
 * `about` {key, id} says whose it is, `name` what the person wrote without a
 * photo, `trouble` why it takes longer.
 */
function countingRow({ about, name, note, picture, time, href, trouble, retry, undo, instead }) {
  const written = trouble ? 'Zapsáno v\u00a0telefonu' : 'Zapsáno, počítá se';
  const title = href ? h('a', { class: 'meal-title', href }, name || written) : h('strong', { class: 'meal-title' }, name || written);
  return h('li', { class: 'meal counting' },
    picture,
    h('span', { class: 'meal-text' },
      title,
      name && h('span', { class: 'dish-fat' }, written),
      note && h('span', { class: 'dish-fat' }, note),
      trouble && status('sending', trouble),
      h('span', { class: 'meal-actions' },
        retry && h('button', { type: 'button', class: 'link', onclick: retry }, 'Odeslat teď'),
        h('button', { type: 'button', class: 'link', 'data-focus': `note-${about.key ?? about.id}`, onclick: () => askNote({ ...about, note: note || name }) }, note || name ? 'Změnit poznámku' : 'Přidat poznámku'),
        instead,
        undo && h('button', { type: 'button', class: 'link', 'data-focus': `undo-${about.key ?? about.id}`, onclick: undo }, 'Vrátit'))),
    h('span', { class: 'meal-side' }, h('time', {}, clock(time))));
}

const deletedRow = ({ key, name, moment: { time } }) => h('li', { class: 'meal deleted' },
  h('span', { class: 'thumbnail' }, icon('remove')),
  h('span', { class: 'meal-text', role: 'status' }, h('strong', { class: 'meal-title' }, 'Smazáno'), h('span', { class: 'dish-fat' }, name)),
  h('button', { type: 'button', class: 'link', 'data-focus': `keep-${key}`, 'aria-label': `Vrátit: ${name}`, onclick: () => bringMealBack(key) }, 'Vrátit'),
  h('time', { class: 'visually-hidden' }, clock(time)));
const bringMealBack = async (key) => { if (!await keepEntry(key)) notice('Už se smazalo, vrátit to nejde.'); };

/** One that only this phone has. */
function countedRow({ key, note, moment, problem, slow, product }) {
  const job = unsent('meal').find((one) => one.key === key) ?? { key };
  const trouble = problem ?? (slow ? 'Odesílá se dlouho, asi je slabý signál' : null);
  return countingRow({
    about: { key }, name: job.small ? '' : brief(note), note: job.small ? note : '', picture: unsentThumbnail(job), time: moment.time, trouble,
    instead: product && productInstead(product, { title: 'Jídlo z\u00a0fotky', moment }),
    retry: trouble && (() => tryAgain(key)),
    // One that never left the phone comes back whole, also with a note.
    undo: (!job.isNoted || !job.tried) && (() => undoJob(key, { title: brief(note) || 'Jídlo z\u00a0fotky', date: moment.date })),
  });
}

/** The revision of a meal that nobody has changed and the model has not finished. */
const UNTOUCHED = 1;
/** The number at the side is what the day is about: fat, or energy without the diet. */
function entryRow({ entry, limits, upset, unmarked, correction, fat, note, isJust, isNoted, product, isPartial, isOff }) {
  const { analysis } = entry;
  const waiting = diary.isWaiting(entry);
  const known = entry.items.length > 0;
  const words = note?.text ?? (known ? noteIn(entry) : analysis?.note);
  // With a note added since it is no slip any more: deleting is on its screen, with a way back.
  const undo = !note && !isNoted && (() => undoEntry(entry, title(entry)));
  const instead = product && productInstead(product, { title: title(entry), moment: { date: entry.date, time: entry.time, meal: entry.meal } });
  if (waiting && !known) {
    return countingRow({
      about: { id: entry.id }, name: analysis.photo ? '' : brief(words), note: analysis.photo ? words : '', picture: thumbnail(entry), time: entry.time,
      href: `#/zaznam/${entry.date}/${entry.id}`, undo: entry.revision === UNTOUCHED && undo, instead,
    });
  }
  return h('li', {}, h('a', { class: 'meal', href: `#/zaznam/${entry.date}/${entry.id}`, 'data-focus': `entry-${entry.id}` },
    thumbnail(entry),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, title(entry)),
      waiting && status('waiting', correctionState(entry) ? 'Opravuje se' : known ? 'Počítá se znovu' : 'Čeká se na hodnoty'),
      correction && status('sending', correction),
      fat && status('sending', fat),
      note && status(note.isRefused ? 'missing' : 'sending', note.isRefused ? `Poznámka se nepřidala. ${note.problem}` : note.problem ?? 'Přidává se poznámka'),
      analysis?.state === 'failed' && status('missing', correctionState(entry) ? 'Oprava se nepovedla' : known ? 'Nový rozbor se nepovedl' : `Bez hodnot, čeká na tebe. ${failureWords(entry, { isOff })}`.trim()),
      !waiting && entry.verdict && shortVerdict(entry, isPartial),
      !waiting && known && entry.unknown?.length > 0 && status('missing', 'Něco v\u00a0tom není započítané'),
      upset && (unmarked ? status('missing', 'Potíže se nezapsaly, otevři jídlo') : status('feeling', 'Nesedlo mi to')),
      analysis?.question && !waiting && h('span', { class: 'meal-question' }, 'Jedna otázka na upřesnění')),
    h('span', { class: 'meal-side' },
      h('strong', {}, known && entry.unknown?.length > 0 && h('span', { class: 'visually-hidden' }, 'nejméně '), known ? (limits ? grams(entry.totals.fat_high, limits.meal) : kcal(entry.totals.kcal)) : '?',
        (limits || !known) && h('span', { class: 'visually-hidden' }, known ? ' tuku' : ' hodnoty chybí')),
      h('time', {}, clock(entry.time)))),
  // It has just come, so what could be done with it a moment ago still can be.
  // A note that was refused waits for the person, however long.
  (isJust || note?.isRefused) && h('p', { class: 'meal-actions' },
    h('button', { type: 'button', class: 'link', 'data-focus': `note-${entry.id}`, onclick: () => askNote({ id: entry.id, note: words || undefined, entry: known ? entry : null }) }, words ? 'Změnit poznámku' : 'Přidat poznámku'),
    note?.isRefused && h('button', { type: 'button', class: 'link', onclick: () => discard(note.key) }, 'Zahodit'),
    isJust && instead,
    isJust && undo && h('button', { type: 'button', class: 'link', 'data-focus': `undo-${entry.id}`, onclick: undo }, 'Vrátit')));
}

/** Does a scan or one of the `jobs` say that this product waits? */
const isShown = (barcode, jobs) => scans().some((scan) => scan.barcode === barcode) || jobs.some(({ source }) => source?.item?.code === barcode);

/** A meal that the server does not have yet, or the values of a product. */
function queuedRow({ key, kind, source, barcode, state, slow, tried, name, said, problem, code, moment }, today, mend) {
  const remove = async () => {
    // What never left the phone can be brought back whole.
    if (!tried && MEAL_JOBS.includes(kind)) await undoJob(key, { title: brief(name ?? '') || 'Jídlo z\u00a0fotky', date: moment.date });
    else if (await confirmed(kind === 'trouble' ? 'Smazat potíže?' : kind === 'food' ? 'Smazat hodnoty z\u00a0obalu?' : 'Smazat jídlo?', tried && state !== 'refused' ? 'Možná už na server dorazilo, pak se smaže i tam.' : 'Ještě není na serveru, takže se nedá vrátit.', 'Smazat', 'Nechat')) await discard(key);
  };
  const back = kind === 'takeback';
  const present = state !== 'sending' ? (problem ?? 'Čeká na odeslání') : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se';
  return h('li', { class: 'meal queued' },
    unsentThumbnail(unsent(...MEAL_JOBS).find((job) => job.key === key) ?? { key, barcode }),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, brief(name ?? '') || (back ? 'Jídlo' : 'Jídlo z fotky')),
      kind === 'food' && h('span', { class: 'dish-fat' }, 'Hodnoty z\u00a0obalu do vlastních potravin'),
      said && h('span', {}, said),
      state === 'refused' ? status('avoid', problem) : status('sending', back ? 'Smaže se, až bude signál' : present),
      (state !== 'sending' || slow) && h('span', { class: 'actions' },
        // Sent once more as it is it would be refused again.
        mend ? h('button', { type: 'button', onclick: () => mend({ key, kind, source, moment }) }, code === 'other_product' ? 'Ukázat výrobek' : 'Upravit')
          : (state === 'refused' || problem || slow) && h('button', { type: 'button', onclick: () => tryAgain(key) }, back ? 'Zkusit teď' : state === 'waiting' ? 'Odeslat teď' : 'Zkusit znovu'),
        back && !tried && h('button', { type: 'button', class: 'link', onclick: () => bringMealBack(key) }, 'Vrátit'),
        !back && h('button', { type: 'button', class: 'link', onclick: remove }, 'Smazat'))),
    h('span', { class: 'meal-side' },
      moment && h('time', {}, clock(moment.time)),
      moment && moment.date !== today && h('span', {}, shortDay(moment.date))));
}

/** The answer in one line; of a menu the dish that suits best. */
function answerLine({ dishes, nothing_left: spent = null, isJudged }, isPartial) {
  const [best] = dishes;
  if (dishes.length > 1 && isJudged && spent) {
    return spent.lightest === null ? h('span', { class: 'meal-best' }, 'Nic lehkého')
      : [h('span', { class: 'meal-best' }, `Nejlehčí ${best.title}`), h('span', { class: 'dish-fat' }, `${mostFat(best.totals)} tuku, ${kcal(best.totals.kcal)}`)];
  }
  const line = best.verdict && isJudged ? shortAdvice(best, isPartial) : h('span', { class: 'dish-fat' }, `${kcal(best.totals.kcal)}, ${mostFat(best.totals)} tuku`);
  // Which one suits best may have changed too.
  return dishes.length > 1 ? [h('span', { class: 'meal-best' }, isJudged ? `Nejlíp ${best.title}` : best.title), line] : line;
}
const answerWords = ({ analysis, dishes, nothing_left: spent = null, isOff }, isJudged) => (dishes.length === 0 ? `bez odpovědi. ${unansweredWords({ analysis }, isOff)}`
  : dishes.length > 1 && isJudged && spent ? (spent.lightest === null ? 'nic lehkého' : `nejlehčí je ${dishes[0].title}`)
  : dishes[0].verdict && isJudged ? `${dishes[0].title}: ${saidAdvice(dishes[0], uncountedWords(now().date) !== null)}` : dishes[0].title);

/** A question of this phone: a job of the queue, or what the server knows about it. */
function askedRow({ id, key, state, problem, slow, note, small, analysis, dishes, nothing_left, created, isJudged }) {
  const sent = id !== undefined;
  const { time } = momentOf(sent ? questions.askedAt({ id, created }) : created);
  return h('li', {}, h('a', { class: 'meal', href: `#/dotaz/${id ?? key}`, 'data-focus': `question-${id ?? key}` },
    sent ? thumbnail({ analysis }) : unsentThumbnail({ key, small }),
    h('span', { class: 'meal-text' },
      h('strong', { class: 'meal-title' }, sent ? questionTitle({ analysis, dishes }) : brief(note) || 'Dotaz z fotky'),
      !sent && status(state === 'refused' ? 'avoid' : 'sending', state !== 'sending' ? (problem ?? 'Čeká na odeslání') : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se'),
      sent && questions.isWaiting({ analysis }) && status('waiting', 'Zjišťuje se'),
      sent && analysis.state === 'failed' && status('missing', 'Nepovedlo se'),
      sent && analysis.state === 'done' && dishes.length > 0 && answerLine({ dishes, nothing_left, isJudged }, uncountedWords(now().date) !== null)),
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
    cancel(close),
  ];
});
