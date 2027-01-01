// A scanned product: what it is, whether it is all right and how much of it,
// one tap to write it down. Every other answer has its sentence and a way on.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { energyEffect, watched } from '../energy.js';
import { doubt, loadDay } from '../diary.js';
import { atOnce, byItselfAtOnce } from '../fitting.js';
import { flagsField, flagWordsOf } from '../flags.js';
import { amount as amountInput, numberOf } from '../form.js';
import { isAbout, isOfMoment } from '../looking.js';
import { holds, isStuck, noJudgement, uncountedWords, watchHolding, withUncounted } from '../holding.js';
import { grams, inHundred, kcal, measure, momentOf, now, number, roundedDown, said, tied } from '../format.js';
import { detailsOf, possible } from '../nutrients.js';
import { foodOnWay, isPrepared, isRewritten, isUnmeasured, itemOf, savePackage } from '../packages.js';
import { balance, creditLine, doubtedFat, doubtsNote, impact, status } from '../parts.js';
import { fatLimits, meetPerson, onDiet } from '../person.js';
import { queue, ready, tryAgain } from '../queue.js';
import { withFood } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { answerOf, forgetScan, isKept, judge, keepAnswer, keepWish, leaveScan, lookAgain, moveScan, reopen, scanName, scanOf, throwScan, toCapture, wayBack, writeScan } from '../scans.js';
import { seen } from '../seen.js';
import { followTables, readAgain, readTable, tableState } from '../tables.js';
import { steady } from '../touch.js';
import { unsentThumbnail } from '../unsent.js';
import { advice, adviceAtOnce, againstAtOnce, askingAdvice, isOnlyAsking, leftNow } from '../verdict.js';
import { changeWhen, takenOffer } from '../when.js';
import { pickPhoto } from '../capture.js';
import { photographInstead } from './capturing.js';
import { checking, tableOfValues } from './checking.js';
import { uncounted } from './uncounted.js';

/** So long after the last digit another amount is judged. */
const PAUSE_MS = 500;
/** So long the judgement of what is wanted is waited for before it can be written without it. */
const PATIENCE_MS = 4000;
/** The server takes no more of one food, in g or ml. */
const MOST = 5000;
const NO_ROOM = 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.';

const packageAddress = (key) => `#/kod/${key}/obal`;
const isComplete = (answer) => answer?.product != null && answer.product.missing.length === 0;
/** Where the scan was made, and where it will be written. */
const homeOf = ({ moment }) => dayAddress(moment.date);

/** The scan is gone: written, thrown away, or from another phone. */
export function gone() {
  location.replace('#/');
  return h('div', {});
}

const tenths = (value) => Math.round(value * 10) / 10;

/** [{label, value}] to choose from by one tap, the last amount first. */
function amountsOf(shown, offered) {
  if (isUnmeasured(shown, offered)) return [];
  const { serving, package: whole } = shown;
  const all = [
    offered.from === 'last' && ['jako minule', offered.value],
    serving && ['porce', serving],
    whole && ['půlka balení', Math.round(whole * 5) / 10],
    whole && ['celé balení', whole],
  ].filter(Boolean);
  if (all.length === 0) all.push(['', offered.value]);
  return all.filter(([, value], index) => all.findIndex(([, other]) => other === value) === index).map(([label, value]) => ({ label, value }));
}

export async function product({ key, session, signal }) {
  const { analyses } = session();
  await ready();
  await reopen(key);
  const job = () => scanOf(key);
  /** What is known about the product now, by the server or only by this phone. */
  const answer = () => answerOf(job());
  if (!job()) return gone();
  // For the energy; without a signal the last known one stays.
  meetPerson().catch((problem) => { if (!(problem instanceof api.ApiError)) throw problem; });

  /** What a tap is about: a finger holds the drawing, never what is known. Its values may come anew from the server. */
  const drawnProduct = seen(() => {
    const { name, unit, per_100: values } = (job() && answer()?.product) || {};
    return JSON.stringify([name, unit, ...['kcal', 'protein', 'carbs', 'fat'].map((one) => values?.[one] ?? null)]);
  }, 'Výrobek má teď jiné hodnoty. Podívej se na ně.');
  const tapped = () => drawnProduct.tapped((one, other) => one === other);

  /** What the person wants: {amount, flags}, `flags` undefined until they say something. */
  let wish = null;
  /** Why there is no answer for it: no signal, or what the server says against it. */
  let offline = false;
  let refusal = null;
  let asking = null;

  const top = h('header', { class: 'answer-top' });
  const body = h('div', { class: 'answer-body' });
  const check = checking({ href: packageAddress(key) });
  const quantity = h('section', { hidden: true });
  const verdict = h('div', { class: 'answer-body', role: 'status' });
  const flagsPart = h('section', { hidden: true });
  const effect = h('div', { class: 'answer-body', role: 'status' });
  const facts = h('div', { class: 'answer-body' });
  const end = h('p', { class: 'entry-remove' });
  const bar = h('nav', { class: 'bar answer-bar product-bar', 'aria-label': 'Co dál' });
  const element = h('article', { class: 'answer product' }, top, body, check.element, quantity, verdict, effect, flagsPart, facts, end, bar);

  const isFresh = (answer) => holds(answer?.asked?.at, job().moment.date);
  /** Is what the answer says about the day, and of how much fits, about the time that is shown? */
  const knowsDay = (answer) => isFresh(answer) && isOfMoment(answer, job().moment);
  /** The answer for what the person wants now, not for what they wanted before. */
  const fits = (answer) => isFresh(answer) && isAbout(answer, { ...wish, moment: job().moment });
  /** Is it to be compared with the limits of the diet? */
  const isWatched = ({ diet, own: isOwn }) => Boolean(diet) || (isOwn === true && onDiet());
  /** Is it an amount that can be judged and written? */
  const isEatable = () => wish?.amount > 0 && wish.amount <= MOST;
  /**
   * Values from a photo that must not be written before the server judges them:
   * who asks wants to know. Else what speaks against it is said by the phone,
   * right there, so that one tap confirms and writes; only when the phone does
   * not know what is left of the day it cannot.
   */
  const isToJudge = (known) => {
    if (!known.unchecked) return false;
    if (job().from === 'question') return true;
    return isWatched(known) && isEatable() && atOnce(item(), job().moment, key) === null;
  };
  /** What the phone itself knows of the flags, null when nobody has said them. */
  const flagsNow = (known) => wish.flags ?? known.product.flags;
  /** What would be written: for another amount than the server has judged it is only counted. */
  const item = (amount = wish.amount) => {
    const { item: offered, product: shown, own: isOwn } = answer();
    return offered.grams === amount ? offered : { ...offered, ...itemOf({ ...offered, unit: shown.unit, per_100: shown.per_100 }, amount), own: isOwn };
  };

  let isSaving = false;
  /** The person has looked at what was read from the photo: from now on the code finds it. Resolves to whether it is saved. */
  const remember = async () => {
    const { barcode } = job();
    const { food, unit, per_100: values, flags: known, flags_from: from, ...shown } = answer().product;
    const name = check.nameOf(shown);
    if (!name) notice('Napiš ještě, jak se to jmenuje.');
    if (!name || isSaving) return false;
    isSaving = true;
    draw();
    try {
      const { kcal: energy, protein, carbs, fat, fiber } = values;
      const { job: left, safe } = await savePackage(barcode, {
        stored: food,
        // Only what a person has said stays; what is evident is told anew each time.
        content: { name, unit, flags: wish?.flags ?? (from === 'product' ? null : known) ?? null, per_100: { ...detailsOf(possible(values, 100)), kcal: energy, protein, carbs, fat, fat_high: fat, fiber: fiber ?? 0 }, codes: [...new Set([...food?.codes ?? [], barcode])] },
      });
      if (!safe) notice(NO_ROOM);
      return left?.state !== 'refused';
    } finally {
      isSaving = false;
      draw();
    }
  };
  /** Only remembers it, and then says whether it is all right. */
  const judgeIt = async () => {
    tapped();
    if (await remember() && job()) await lookAgain(key);
  };

  const write = async () => {
    const check = tapped();
    if (!isEatable() || refusal) {
      // What is wrong with an amount is said at its field.
      own.focus();
      if (refusal) notice(refusal);
      return;
    }
    let { moment } = job();
    if (!moment.time && !moment.meal) {
      moment = null;
      await changeWhen({ date: job().moment.date }, (chosen) => { moment = chosen; });
    }
    if (!moment || !job()) return;
    check();
    const { amount, flags: chosen } = wish;
    // They go with the item, so that nobody takes them for what the person said.
    const { flags: evident, flags_from: from } = answer().unchecked && !chosen ? answer().product : {};
    if (answer().unchecked && (!await remember() || !job())) return;
    const said = chosen ?? (answer().own ? answer().product.flags ?? undefined : undefined);
    const safe = await writeScan(job(), { item: { ...item(amount), ...(from === 'product' && { flags: evident }) }, flags: said, moment });
    // The day shows what was written, with the way back.
    location.replace(dayAddress(moment.date));
    if (!safe) notice(NO_ROOM);
  };
  /** Is a photo of the table just made small? */
  let isPreparing = false;
  const analyse = async () => {
    const address = homeOf(job());
    await toCapture(job());
    // The day opens what is half written.
    location.replace(address);
  };
  /** The picker may never answer, so nothing waits for it. */
  const photograph = () => { photographInstead(job().moment.date, () => forgetScan({ key })); };
  const photographTable = async () => {
    const file = await pickPhoto({ camera: true });
    if (!job()) return;
    isPreparing = true;
    draw();
    try {
      const { safe } = await readTable(job().barcode, file);
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se fotka odešle.');
    } catch (problem) {
      if (!(problem instanceof api.ApiError)) throw problem;
      notice(problem.message);
    } finally {
      isPreparing = false;
      draw();
    }
  };
  const throwAway = async () => {
    const address = homeOf(job());
    await throwScan(job());
    location.replace(address);
  };

  // ── how much ──────────────────────────────────────────────────────────

  const own = amountInput('product-amount', NaN, { unit: () => answer().product.unit });
  let typing = 0;
  /** What was asked before is of no use any more. */
  const changed = (changes = {}) => {
    clearTimeout(typing);
    asking?.abort();
    refusal = null;
    if ('amount' in changes) isGuess = false;
    wish = wish && { ...wish, ...changes };
    draw();
  };
  const want = (changes) => {
    changed(changes);
    if (wish) keepWish(key, { amount: isEatable() && !isGuess ? wish.amount : undefined, flags: wish.flags });
    refresh();
  };
  const show = (value) => { own.value = value > 0 ? String(value).replace('.', ',') : ''; };
  own.addEventListener('input', () => {
    // The diary keeps tenths of a gram.
    const value = tenths(numberOf(own));
    changed({ amount: value > 0 ? value : NaN });
    if (value > 0) typing = setTimeout(want, PAUSE_MS);
  });
  own.addEventListener('change', () => { if (wish?.amount > 0) show(wish.amount); });
  const take = (value) => {
    show(value);
    want({ amount: value });
  };
  const choices = h('div', { class: 'choices amounts', role: 'group', 'aria-label': 'Kolik' });
  const most = h('div', { id: 'product-most' });
  own.setAttribute('aria-describedby', most.id);
  const tooMuch = () => `Nejvýš ${number(MOST)}\u00a0${answer().product.unit}. Zkontroluj, jestli to není překlep.`;
  const drawQuantity = (known, offered) => {
    const { product: shown, most: limit } = known;
    if (!quantity.hasChildNodes()) {
      show(wish.amount);
      fill(quantity, h('h2', {}, 'Kolik'), choices,
        h('div', { class: 'own-amount' }, h('label', { for: own.id }, isUnmeasured(shown, offered) ? 'Kolik toho bylo' : 'Jiné množství'), h('span', { class: 'item-grams' }, own, h('span', { 'aria-hidden': 'true' }, shown.unit))),
        most);
    }
    const said = (value) => measure({ grams: value, unit: shown.unit });
    fill(choices, amountsOf(shown, offered).map(({ label: name, value }) => h('button', {
      type: 'button', 'aria-pressed': String(value === wish.amount), 'data-focus': `amount-${value}`, onclick: () => take(value),
    }, h('strong', {}, said(value)), name && h('small', {}, name))));
    // With nothing left the verdict says why.
    // How much fits nobody can say when something of the day is not counted.
    const isPartial = uncountedWords(job().moment.date, key) !== null;
    const room = knowsDay(known) && !isPartial ? roundedDown(limit ?? 0) : 0;
    const isTooMuch = wish.amount > MOST;
    own.setAttribute('aria-invalid', String(isTooMuch));
    if (isTooMuch) fill(most, h('p', { class: 'error', role: 'alert' }, tooMuch()));
    else if (!(wish.amount > 0)) fill(most, h('p', { class: 'hint' }, 'Napiš, kolik to bude.'));
    else fill(most, room > 0 && h('p', { class: 'fitting' }, `Vejde se nejvýš asi ${said(room)}.`,
      wish.amount > limit && h('button', { type: 'button', class: 'link', 'data-focus': 'most', onclick: () => take(room) }, 'Vzít tolik')));
  };

  // ── is it all right ───────────────────────────────────────────────────

  /** What the person has written down from the package, when the server did not take it. */
  const unsaved = () => {
    const food = foodOnWay(job().barcode);
    return food?.state === 'refused' && h('div', { class: 'doubts' },
      h('p', {}, `Hodnoty z\u00a0obalu se neuložily. ${food.problem}`),
      h('a', { class: 'button', href: packageAddress(key) }, 'Upravit hodnoty'));
  };
  /** Does nobody know about the signal yet that it is missing? */
  const isOffline = (known) => offline || (known.own === true && Boolean(foodOnWay(job().barcode)?.problem ?? job().problem));

  const drawVerdict = (known) => {
    const height = verdict.offsetHeight;
    const { product: { doubts }, verdict: judged, diet, energy } = known;
    const warning = unsaved() || (!known.unchecked && doubtsNote(doubts, h('a', { class: 'button', href: packageAddress(key) }, 'Opravit podle obalu')));
    verdict.style.minHeight = '';
    if (!isEatable() || refusal) {
      // None or too much of it says so at the field.
      fill(verdict, refusal && status('missing', tied(refusal)), warning);
      fill(effect);
      return;
    }
    const isJudged = fits(known);
    const eaten = item();
    // The fat comes first for who watches it.
    const [energyOf, fatOf] = [kcal(eaten.kcal), `${doubtedFat(eaten)} tuku`];
    const values = () => h('p', { class: 'answer-energy' }, h('strong', {}, isWatched(known) ? fatOf : energyOf), ` ${isWatched(known) ? energyOf : fatOf}`);
    if (!isWatched(known)) {
      fill(verdict, values(), warning);
      fill(effect);
      return;
    }
    // For the blink of an eye before the answer nothing under it moves.
    if (!isJudged && !isOffline(known)) verdict.style.minHeight = `${height}px`;
    const isAsking = isJudged && judged && isOnlyAsking(judged);
    // The question stands right under what it is about, and stays there.
    if (isAsking && !flagsPart.hidden && flagsPart.previousElementSibling !== verdict) verdict.after(flagsPart);
    const partial = uncounted(job().moment.date, key);
    const left = isJudged && judged && leftNow(diet, uncountedWords(job().moment.date, key)?.isMeal);
    // What is sure without the day is said at once, but it never calms.
    const itself = known.unchecked && isToJudge(known) && byItselfAtOnce(eaten);
    fill(verdict,
      itself && againstAtOnce(itself, eaten, fatLimits(), flagsNow(known)) && adviceAtOnce(itself, eaten, fatLimits(), flagsNow(known)),
      isAsking ? askingAdvice(Boolean(partial))
        : known.unchecked && !isToJudge(known) ? adviceAtOnce(atOnce(eaten, job().moment, key), eaten, fatLimits(), flagsNow(known))
          : isJudged && judged ? advice({ verdict: judged }, Boolean(partial)) : h('div', { class: 'advice' }, status('waiting', known.unchecked ? 'Posoudí se, až hodnoty potvrdíš.' : noJudgement({ at: known.asked?.at, date: job().moment.date, offline: isOffline(known) }))),
      partial,
      warning,
      left && h('p', { class: 'fitting' }, left));
    // What is left of another day, or was left some time ago, says nothing.
    if (!knowsDay(known)) {
      fill(effect, values());
      return;
    }
    const after = withUncounted(withFood({ totals: {}, meals: [], diet, energy }, { totals: eaten }), job().moment.date, key);
    const { over, text, bound } = balance(after.diet);
    const today = job().moment.date === now().date;
    const rest = over ? `${today ? 'pak budeš dnes' : 'ten den to pak je'} ${bound}${text} přes limit` : `pak ${today ? 'dnes' : 'ten den'} zbude ${bound}${text}`;
    const spent = watched(after);
    fill(effect,
      impact(after.diet, eaten.fat_high, h('strong', {}, `${doubtedFat(eaten, diet.limits)} tuku`), `${rest}.`),
      spent && energyEffect(eaten, spent, { today }));
  };

  /** Where flags that nobody has to be asked about come from, in words. */
  const SETTLED = { last: 'jako minule', product: 'podle údajů o\u00a0výrobku' };
  let flags = null;
  const drawFlags = (known) => {
    const { flags: chosen, flags_from: from } = known.product;
    // In an own food they are said once for ever, and there they are changed.
    flagsPart.hidden = !isWatched(known) || from === 'own_food';
    if (flagsPart.hidden || flags) return;
    const ask = () => {
      flags = flagsField(wish.flags ?? chosen, { settled: true, changed: () => want({ flags: flags.read() ?? undefined }) });
      fill(flagsPart, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element);
    };
    // What is known is only said; the question would cost a look and a scroll.
    if (chosen && from in SETTLED && !wish.flags) {
      fill(flagsPart, h('p', { class: 'capture-when' }, h('span', {}, `${flagWordsOf(chosen)}, ${SETTLED[from]}`),
        h('button', { type: 'button', class: 'link', 'data-focus': 'flags', onclick: ask }, 'Změnit')));
    } else ask();
  };

  const drawFacts = ({ product: { per_100: values, unit, source, doubts, credit } }) => {
    const eaten = isEatable() && item();
    const value = (name, text) => h('div', {}, h('dt', {}, name), h('dd', {}, text));
    const inside = [['tuky', values.fat], ['z toho nasycené', values.saturated_fat], ['cukry', values.sugars], ['sůl', values.salt]]
      .filter(([, one]) => one != null).map(([name, one]) => `${name} ${number(one)}\u00a0g${name === 'tuky' && values.fat_high > one ? ` (možná až ${number(values.fat_high)}\u00a0g)` : ''}`).join(', ');
    fill(facts,
      eaten && h('dl', { class: 'values' }, value('Energie', kcal(eaten.kcal)), value('Bílkoviny', grams(eaten.protein)), value('Sacharidy', grams(eaten.carbs))),
      h('p', { class: 'hint' }, `${inHundred(unit).replace('ve', 'Ve')}: ${inside}.`),
      source === 'own_food' ? h('p', { class: 'hint' }, foodOnWay(job().barcode) ? 'Hodnoty, které máš z\u00a0obalu, se uloží samy, jakmile bude signál. ' : 'Hodnoty z\u00a0tvých vlastních potravin. ', h('a', { href: packageAddress(key) }, 'Upravit'))
        : doubts.length === 0 && h('p', { class: 'hint' }, 'Nesedí to s obalem? ', h('a', { href: packageAddress(key) }, 'Opravit podle obalu')),
      credit && creditLine(credit));
  };

  // ── the rest of the screen ────────────────────────────────────────────

  const drawTop = ({ moment, created, taken }) => {
    const shown = answer()?.product;
    const move = async (chosen) => { await moveScan(job(), chosen); want(); };
    const change = () => changeWhen(job().moment, move);
    const about = [shown?.brand && !shown.name.includes(shown.brand) && shown.brand, shown && !isPrepared(shown) && shown.quantity].filter(Boolean).join(', ');
    fill(top, unsentThumbnail(job()),
      h('div', {},
        h('h1', {}, tied(scanName(job()))),
        about && h('p', {}, about),
        h('p', { class: 'capture-when' }, h('span', {}, moment.time ? said(moment, now().date) : `načteno ${said(momentOf(created), now().date)}`),
          h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: change }, 'Změnit čas')),
        takenOffer(taken, moment, move)));
  };

  const back = () => h('a', { class: 'button', href: wayBack(key) ?? homeOf(job()) }, 'Zpět');
  const toPhoto = () => job().small && analyses.available && h('button', { type: 'button', class: 'other', 'data-focus': 'analyse', onclick: analyse }, 'Rozebrat fotku');
  /** After a photo its place is where the photo had "Zapsat", for the finger that is on its way. What comes over it says what it does. */
  const drawBar = (main) => {
    const other = toPhoto();
    bar.classList.toggle('with-photo', Boolean(other));
    fill(bar, other && main, back(), other || main);
  };
  const photo = (text, isMain) => h('button', { type: 'button', class: isMain && 'primary', onclick: photographTable }, text);
  /** The values from the package: a photo of its table is the short way, to copy them is the other one. */
  const byHand = (text = 'Opsat z\u00a0obalu') => h('a', { class: 'button primary', href: packageAddress(key) }, text);
  const drawWays = (text = 'Vyfotit tabulku') => drawBar(analyses.available ? photo(text, true) : byHand());
  const orByHand = () => analyses.available && h('p', { class: 'quiet-link' }, h('a', { class: 'button link', href: packageAddress(key) }, 'Opsat z\u00a0obalu'));
  const again = (text = 'Zkusit znovu') => h('button', { type: 'button', onclick: () => lookAgain(key) }, text);

  /** On its way: nothing is known but the digits. */
  const drawWaiting = ({ state, problem, slow, kept, called }) => {
    const isLost = state !== 'refused' && Boolean(problem || slow);
    fill(body,
      state === 'refused' ? status('avoid', problem)
        : problem ? status('sending', `Čeká na signál.${!kept ? ' Výrobek se zjistí sám.' : called ? ' Výrobek je uložený, hodnoty se zjistí samy.' : ' Kód je uložený, výrobek se zjistí sám.'}`)
          : status('waiting', slow ? 'Trvá to déle než obvykle…' : 'Hledá se výrobek…'),
      !kept ? h('p', {}, 'Telefon nemá místo, kód se do něj neuložil. Nech aplikaci otevřenou, nebo jídlo ', h('a', { href: `#/novy/${job().moment.date}` }, 'zapiš hned ručně'), '.')
        : isLost && h('p', { class: 'hint' }, `Můžeš to zavřít, ${called ? 'výrobek' : 'kód'} najdeš na dnešku.`),
      (state === 'refused' || problem || slow) && h('div', { class: 'actions' }, state === 'refused'
        ? h('a', { class: 'button', href: `#/novy/${job().moment.date}` }, 'Zapsat ručně')
        : h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Zkusit teď')),
      isLost && orByHand());
    // The package is in the hand now, with a signal or without it.
    if (isLost) drawWays();
    else drawBar(null);
  };

  /** The photo of the table is on its way, or it did not help. */
  const drawTable = ({ state, message, code, slow }) => {
    const isFailed = state === 'failed';
    const retry = async () => {
      await readAgain(job().barcode).catch((problem) => {
        if (!(problem instanceof api.ApiError)) throw problem;
        notice(problem.message);
      });
      follow();
    };
    fill(body,
      isFailed ? status('missing', tied(message))
        : state === 'waiting' ? status('sending', 'Čeká na signál. Fotka tabulky je uložená, přečte se sama.')
          : status('waiting', slow ? 'Trvá to déle než obvykle…' : 'Čte se tabulka z\u00a0obalu…'),
      !isFailed && !isPreparing && h('p', { class: 'hint' }, 'Můžeš to zavřít, najdeš to na dnešku.'),
      isFailed && code !== 'no_label' && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: retry }, 'Zkusit znovu')),
      orByHand());
    if (isFailed) drawWays('Vyfotit znovu');
    else drawBar(null);
  };
  /** Something in the table could not be read. */
  const drawUnread = ({ product: shown }) => {
    fill(body,
      status('missing', 'V\u00a0tabulce se nepodařilo přečíst všechno.'),
      shown.doubts.map(({ message }) => h('p', {}, tied(message))),
      tableOfValues(shown),
      h('div', { class: 'actions' }, photo('Vyfotit znovu')));
    drawBar(byHand('Doplnit podle obalu'));
  };

  /** Not known, or not enough to count with. */
  const drawUnknown = ({ state, message, product: shown }) => {
    const passing = ['busy', 'unavailable'].includes(state);
    const isShops = state === 'shop_code';
    fill(body,
      status('missing', tied(message ?? 'O výrobku chybí některé hodnoty.')),
      shown?.doubts.map(({ message: why }) => h('p', {}, tied(why))),
      isShops
        ? analyses.available && !job().small && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: photograph }, 'Vyfotit jídlo'))
        : [passing && h('div', { class: 'actions' }, again()), orByHand()],
      shown?.credit && creditLine(shown.credit));
    if (isShops) drawBar(null);
    else drawWays();
  };

  /** The amount is only a guess of the phone, until the server knows a better one or the person says it. */
  let isGuess = false;
  /** What is wanted before the person says anything. */
  const firstWish = ({ product: shown, amount, own: isOwn }, { wish: before }) => {
    isGuess = isOwn === true && before?.amount === undefined;
    return {
      amount: before?.amount ?? (isUnmeasured(shown, amount) ? NaN : amount.value),
      // In an own food they were said for ever.
      flags: shown.flags_from === 'own_food' ? undefined : before?.flags ?? (shown.flags_from === 'asked' ? shown.flags : undefined),
    };
  };
  /** When the last answer on the screen was asked for, and the last one about this very wish. */
  let seenAt = null;
  let judgedAt = null;
  /**
   * Whoever looked the code up again did not know what is wanted here, so an
   * answer about something else is asked about anew at once. Only when it
   * comes: one that waits for something in the phone would be asked for ever.
   */
  const lookAt = (known) => {
    if (known.own || !known.asked || known.asked.at === seenAt) return;
    seenAt = known.asked.at;
    if (seenAt === judgedAt || !isEatable() || fits(known)) return;
    isNew = false;
    queueMicrotask(refresh);
  };

  /** Since when the judgement of what is wanted is on its way, null when none is. */
  let pendingSince = null;
  let patience = 0;
  /** `no`, `soon` while it is worth waiting for, then `late`. */
  const pending = (known) => {
    const isOn = isWatched(known) && isEatable() && !known.unchecked && !refusal && !fits(known) && !isOffline(known) && !isStuck(job().moment.date);
    if (!isOn) {
      clearTimeout(patience);
      pendingSince = null;
      return 'no';
    }
    if (pendingSince === null) {
      pendingSince = Date.now();
      patience = setTimeout(draw, PATIENCE_MS + 1);
    }
    return Date.now() - pendingSince < PATIENCE_MS ? 'soon' : 'late';
  };
  /** Was today loaded for the values from the photo? */
  let isDayAsked = false;
  let drawn = '';
  const draw = steady(() => {
    const shown = job();
    if (!shown || signal.aborted) return;
    drawnProduct.draw();
    const known = answer();
    const complete = isComplete(known);
    if (complete && (!wish || (isGuess && !known.own))) {
      wish = firstWish(known, shown);
      show(wish.amount);
    }
    if (complete) lookAt(known);
    const waits = complete ? pending(known) : 'no';
    if (known?.unchecked && !isDayAsked) {
      // It was loaded for another screen, and what was eaten since is not in it.
      isDayAsked = true;
      doubt();
      queueMicrotask(followDay);
    }
    const today = complete && known.unchecked && isEatable() && atOnce(item(), shown.moment, key);
    const food = foodOnWay(shown.barcode);
    const table = isPreparing ? { state: 'reading' } : tableState(shown.barcode);
    const shape = JSON.stringify([shown, known, uncountedWords(shown.moment.date, key), waits, today, table, isPreparing, isSaving, food && [food.state, food.problem], wish, refusal, offline, complete && isFresh(known), complete && noJudgement({ at: known.asked?.at, date: shown.moment.date, offline })]);
    if (shape === drawn) return;
    drawn = shape;
    drawTop(shown);
    for (const part of [quantity, verdict, effect, facts]) part.hidden = !complete;
    check.element.hidden = !complete || !known.unchecked;
    body.hidden = complete;
    if (complete) {
      drawQuantity(known, shown.offered ?? known.amount);
      drawFlags(known);
      drawVerdict(known);
      drawFacts(known);
      if (known.unchecked) {
        check.draw(known.product);
        facts.hidden = true;
      }
      const isAsked = isToJudge(known);
      const isSaid = known.unchecked && !isAsked && isWatched(known) && isEatable();
      // What speaks against it stands before the table, and the button repeats it.
      const against = isSaid && againstAtOnce(atOnce(item(), shown.moment, key), item(), fatLimits(), flagsNow(known));
      const before = isSaid ? top : quantity;
      if (before.nextElementSibling !== verdict) before.after(verdict);
      drawBar(h('button', { type: 'button', class: 'primary', 'data-focus': 'write', disabled: waits === 'soon', 'aria-busy': String(isSaving), onclick: isAsked ? judgeIt : write },
        isSaving ? 'Ukládám…' : waits === 'soon' ? 'Posuzuje se…' : waits === 'late' ? 'Zapsat bez posouzení' : isAsked ? 'Sedí, posoudit' : against ? `${against[0].toUpperCase()}${against.slice(1)}, i\u00a0tak zapsat` : known.unchecked ? 'Sedí, zapsat' : toPhoto() ? 'Zapsat výrobek' : 'Zapsat'));
    } else {
      wish = null;
      flags = null;
      flagsPart.hidden = true;
      fill(quantity);
      if (table && table.state !== 'read') drawTable(table);
      else if (known?.unchecked) drawUnread(known);
      else if (shown.state === 'answered') drawUnknown(known);
      else drawWaiting(shown);
    }
    fill(end, isKept(shown) && h('button', { type: 'button', class: 'link danger', onclick: throwAway }, 'Zahodit'));
  }, signal);

  /** What is wanted now is judged again, also from time to time: the day may have changed. */
  let isNew = isFresh(job().answer);
  const refresh = refreshing(async () => {
    // What has just come is asked about again only later.
    if (isNew) {
      isNew = false;
      return 'settled';
    }
    const asked = job();
    // Before the values from the package are there, it would be about another product.
    if (!asked || asked.state !== 'answered' || isRewritten(asked.barcode) || !isComplete(asked.answer) || !isEatable() || refusal) return 'settled';
    const { signal: cancelled } = asking = new AbortController();
    try {
      const fresh = await judge(asked, wish, { cancel: cancelled });
      // Something else is wanted meanwhile, and asked about.
      if (signal.aborted || cancelled.aborted || !job()) return 'settled';
      offline = false;
      refusal = null;
      judgedAt = fresh.asked.at;
      if (isComplete(fresh)) await keepAnswer(asked, fresh);
      else await lookAgain(key);
    } catch (problem) {
      if (signal.aborted || cancelled.aborted) return 'settled';
      if (problem.status === 404) {
        // The server has forgotten it, so it has to be found again.
        await lookAgain(key);
        return 'settled';
      }
      if (!(problem instanceof api.ApiError) || problem instanceof api.LoginNeeded) throw problem;
      offline = problem.passing;
      if (!offline) refusal = problem.message;
    } finally {
      draw();
    }
    return offline ? 'offline' : 'settled';
  }, signal);

  /** Are values from the photo on the screen, which the phone judges by itself? */
  const isByPhone = () => !signal.aborted && job() !== null && Boolean(answer()?.unchecked);
  /** Today as the server has it now, for as long as the phone judges by it: something may be written elsewhere, or still be analysed. */
  const followDay = refreshing(async () => {
    const { today } = session();
    if (!isByPhone() || job().moment.date !== today) return 'settled';
    try {
      await loadDay(today, today);
      return isByPhone() ? 'waiting' : 'settled';
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || problem instanceof api.LoginNeeded) throw problem;
      return 'offline';
    } finally {
      if (isByPhone()) draw();
    }
  }, signal);
  document.addEventListener('visibilitychange', () => {
    if (!isByPhone()) return;
    doubt();
    draw();
    if (!document.hidden) followDay();
  }, { signal });
  // A day that does not come gets old too.
  const aging = setInterval(() => { if (isByPhone()) draw(); }, 2000);

  // The photo of the table is read by the model, which takes a while.
  const follow = refreshing(async () => (await followTables() ? 'waiting' : 'settled'), signal);
  queue.addEventListener('sent', ({ detail: { job: done } }) => { if (done.kind === 'table') follow(); }, { signal });
  watchHolding(() => job() !== null && isFresh(job().answer), { draw, ask: refresh }, signal);
  signal.addEventListener('abort', () => {
    clearTimeout(typing);
    clearTimeout(patience);
    clearInterval(aging);
    asking?.abort();
    if (!location.hash.startsWith(`#/kod/${key}`)) leaveScan(key);
  });
  draw();
  refresh();
  follow();
  return element;
}
