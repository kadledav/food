// A scanned product: what it is, whether it is all right and how much of it,
// one tap to write it down. Every other answer has its sentence and a way on.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { energyEffect, watched } from '../energy.js';
import { flagsField } from '../flags.js';
import { amount as amountInput, numberOf } from '../form.js';
import { isAbout, isOfMoment } from '../looking.js';
import { fullDay, grams, inHundred, kcal, measure, momentOf, now, number, roundedDown, said, tied } from '../format.js';
import { balance, doubtedFat, impact, status } from '../parts.js';
import { meetPerson } from '../person.js';
import { queue, ready, tryAgain } from '../queue.js';
import { withFood } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { forgetScan, isKept, judge, keepAnswer, keepTyped, keepWish, leaveScan, lookAgain, moveScan, reopen, scanName, scanOf, toCapture, writeScan } from '../scans.js';
import { unsentThumbnail } from '../unsent.js';
import { advice, askingAdvice, isOnlyAsking, mealSoFar } from '../verdict.js';
import { changeWhen, takenOffer } from '../when.js';
import { photographInstead } from './capturing.js';
import { foodForm } from './foods.js';

/** So long after the last digit another amount is judged. */
const PAUSE_MS = 500;
/** What else was eaten since an older answer came, it does not know. */
const FRESH_MS = 60_000;
/** The server takes no more of one food, in g or ml. */
const MOST = 5000;
const NO_ROOM = 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.';

const packageAddress = (key) => `#/kod/${key}/obal`;
const isComplete = (answer) => answer?.product != null && answer.product.missing.length === 0;
/** Where the scan was made, and where it will be written. */
const homeOf = ({ moment }) => dayAddress(moment.date);

/** The scan is gone: written, thrown away, or from another phone. */
function gone() {
  location.replace('#/');
  return h('div', {});
}

const tenths = (value) => Math.round(value * 10) / 10;

/** So much of the product with its values, from those in 100: the ones of another amount are rounded already. */
function itemOf({ product: { per_100: values, unit, source }, item, code }, amount) {
  const share = (value) => ((value ?? 0) * amount) / 100;
  const { kcal: energy, protein, carbs, fat, fat_high: high, fiber } = values;
  return {
    name: item.name, grams: amount, unit, source, code,
    kcal: share(energy), protein: share(protein), carbs: share(carbs), fat: share(fat), fat_high: share(high ?? fat), fiber: share(fiber),
  };
}

/** The values are of the food as it is eaten, not of what is in the package. */
const isPrepared = ({ doubts }) => doubts.some(({ code }) => code === 'prepared');
/** Prepared food of an unknown portion: any number would be made up. */
const isUnmeasured = (shown, { from }) => from === 'usual' && isPrepared(shown);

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

/** Who has written the values down, as the licence wants it. */
const creditLine = ({ name, url, licence, licence_url: terms, fetched }) => h('p', { class: 'hint credit' }, 'Hodnoty z ',
  h('a', { href: url, target: '_blank', rel: 'noopener' }, name), ', licence ',
  h('a', { href: terms, target: '_blank', rel: 'noopener' }, licence), `, staženo ${fullDay(fetched)}.`);

export async function product({ key, session, signal }) {
  const { analyses } = session();
  await ready();
  await reopen(key);
  const job = () => scanOf(key);
  if (!job()) return gone();
  // For the energy; without a signal the last known one stays.
  meetPerson().catch((problem) => { if (!(problem instanceof api.ApiError)) throw problem; });

  /** What the person wants: {amount, flags}, `flags` undefined until they say something. */
  let wish = null;
  /** Why there is no answer for it: no signal, or what the server says against it. */
  let offline = false;
  let refusal = null;
  let asking = null;
  const opened = Date.now();

  const top = h('header', { class: 'answer-top' });
  const body = h('div', { class: 'answer-body' });
  const quantity = h('section', { hidden: true });
  const verdict = h('div', { class: 'answer-body', role: 'status' });
  const flagsPart = h('section', { hidden: true });
  const effect = h('div', { class: 'answer-body', role: 'status' });
  const facts = h('div', { class: 'answer-body' });
  const end = h('p', { class: 'entry-remove' });
  const bar = h('nav', { class: 'bar answer-bar product-bar', 'aria-label': 'Co dál' });
  const element = h('article', { class: 'answer product' }, top, body, quantity, verdict, effect, flagsPart, facts, end, bar);

  const isFresh = ({ asked }) => asked !== undefined && asked.at > opened - FRESH_MS;
  /** Is what the answer says about the day, and of how much fits, about the time that is shown? */
  const knowsDay = (answer) => isFresh(answer) && isOfMoment(answer, job().moment);
  /** The answer for what the person wants now, not for what they wanted before. */
  const fits = (answer) => isFresh(answer) && isAbout(answer, { ...wish, moment: job().moment });
  /** Is it an amount that can be judged and written? */
  const isEatable = () => wish?.amount > 0 && wish.amount <= MOST;
  /** What would be written: for another amount than the server has judged it is only counted. */
  const item = () => {
    const { answer } = job();
    return answer.item.grams === wish.amount ? answer.item : itemOf(answer, wish.amount);
  };

  const write = async () => {
    if (!isEatable() || refusal) {
      own.focus();
      notice(refusal ?? (wish.amount > MOST ? tooMuch() : 'Napiš, kolik to bude.'));
      return;
    }
    let { moment } = job();
    if (!moment.time && !moment.meal) {
      moment = null;
      await changeWhen({ date: job().moment.date }, (chosen) => { moment = chosen; });
    }
    if (!moment || !job()) return;
    const safe = await writeScan(job(), { item: item(), flags: wish.flags, moment });
    // The day shows what was written, with the way back.
    location.replace(dayAddress(moment.date));
    if (!safe) notice(NO_ROOM);
  };
  const analyse = async () => {
    const address = homeOf(job());
    await toCapture(job());
    // The day opens what is half written.
    location.replace(address);
  };
  /** The picker may never answer, so nothing waits for it. */
  const photograph = (isLabel) => {
    const { barcode, moment, answer } = job();
    photographInstead(moment.date, isLabel ? { code: barcode, unit: answer?.product?.unit ?? 'g' } : null, () => forgetScan({ key }));
  };
  const throwAway = async () => {
    const address = homeOf(job());
    await forgetScan({ key });
    location.replace(address);
  };

  // ── how much ──────────────────────────────────────────────────────────

  const own = amountInput('product-amount', NaN);
  let typing = 0;
  /** What was asked before is of no use any more. */
  const changed = (changes = {}) => {
    clearTimeout(typing);
    asking?.abort();
    refusal = null;
    wish = wish && { ...wish, ...changes };
    draw();
  };
  const want = (changes) => {
    changed(changes);
    if (wish) keepWish(key, { amount: isEatable() ? wish.amount : undefined, flags: wish.flags });
    refresh();
  };
  const show = (value) => { own.value = value > 0 ? String(value).replace('.', ',') : ''; };
  own.addEventListener('input', () => {
    // The diary keeps tenths of a gram.
    const value = tenths(numberOf(own.value));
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
  const tooMuch = () => `Nejvýš ${number(MOST)}\u00a0${job().answer.product.unit}. Zkontroluj, jestli to není překlep.`;
  const drawQuantity = (answer, offered) => {
    const { product: shown, most: limit } = answer;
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
    const room = knowsDay(answer) ? roundedDown(limit ?? 0) : 0;
    const isTooMuch = wish.amount > MOST;
    own.setAttribute('aria-invalid', String(isTooMuch));
    if (isTooMuch) fill(most, h('p', { class: 'error', role: 'alert' }, tooMuch()));
    else fill(most, room > 0 && h('p', { class: 'fitting' }, `Vejde se nejvýš asi ${said(room)}.`,
      wish.amount > limit && h('button', { type: 'button', class: 'link', 'data-focus': 'most', onclick: () => take(room) }, 'Vzít tolik')));
  };

  // ── is it all right ───────────────────────────────────────────────────

  const noJudgement = (answer) => (isFresh(answer) || !answer.asked ? 'Posouzení přijde se signálem.'
    : `Naposledy posouzeno ${said(momentOf(answer.asked.at), now().date)}, od té doby se den mohl změnit. Nové posouzení přijde se signálem.`);
  const drawVerdict = (answer) => {
    const height = verdict.offsetHeight;
    const { product: { doubts }, verdict: judged, diet, energy } = answer;
    const warning = doubts.length > 0 && h('div', { class: 'doubts' },
      doubts.map(({ message }) => h('p', {}, tied(message))),
      h('a', { class: 'button', href: packageAddress(key) }, 'Opravit podle obalu'));
    verdict.style.minHeight = '';
    if (!(wish.amount > 0)) {
      fill(verdict, status('missing', 'Napiš, kolik to bude.'), warning);
      fill(effect);
      return;
    }
    if (!isEatable() || refusal) {
      // Too much of it says so at the field.
      fill(verdict, refusal && status('missing', tied(refusal)), warning);
      fill(effect);
      return;
    }
    const isJudged = fits(answer);
    const eaten = item();
    const values = () => h('p', { class: 'answer-energy' }, h('strong', {}, kcal(eaten.kcal)), ` ${doubtedFat(eaten)} tuku`);
    if (!diet) {
      fill(verdict, values(), warning);
      fill(effect);
      return;
    }
    const after = withFood({ totals: {}, meals: [], diet, energy }, { totals: eaten });
    const { over, text, bound } = balance(after.diet);
    const today = job().moment.date === now().date;
    const rest = over ? `${today ? 'pak budeš dnes' : 'ten den to pak je'} ${bound}${text} přes limit` : `pak ${today ? 'dnes' : 'ten den'} zbude ${bound}${text}`;
    const spent = watched(after);
    // For the blink of an eye before the answer nothing under it moves.
    if (!isJudged && !offline) verdict.style.minHeight = `${height}px`;
    const isAsking = isJudged && judged && isOnlyAsking(judged);
    // The question stands right under what it is about, and stays there.
    if (isAsking && !flagsPart.hidden && flagsPart.previousElementSibling !== verdict) verdict.after(flagsPart);
    fill(verdict,
      isAsking ? askingAdvice() : isJudged && judged ? advice({ verdict: judged }) : h('div', { class: 'advice' }, status('waiting', offline ? noJudgement(answer) : 'Počítám…')),
      warning,
      isJudged && judged && mealSoFar(judged) && h('p', { class: 'fitting' }, mealSoFar(judged)));
    // What is left of another day, or was left some time ago, says nothing.
    if (!knowsDay(answer)) fill(effect, values());
    else fill(effect,
      impact(after.diet, eaten.fat_high, h('strong', {}, `${doubtedFat(eaten, diet.limits)} tuku`), `${rest}.`),
      spent && energyEffect(eaten, spent, { today }));
  };

  let flags = null;
  const drawFlags = ({ product: { flags: known, flags_from: from }, diet }) => {
    // In an own food they are said once for ever, and there they are changed.
    flagsPart.hidden = !diet || from === 'own_food';
    if (flagsPart.hidden || flags) return;
    flags = flagsField(wish.flags ?? known, { noneFirst: true, changed: () => want({ flags: flags.read() ?? undefined }) });
    fill(flagsPart, h('h2', {}, 'Je v tom něco z tohohle?'), from === 'last' && h('p', { class: 'hint' }, 'Jako minule. Když je to jinak, změň to.'), flags.element);
  };

  const drawFacts = ({ product: { per_100: values, unit, source, doubts, credit } }) => {
    const eaten = isEatable() && item();
    const value = (name, text) => h('div', {}, h('dt', {}, name), h('dd', {}, text));
    const inside = [['tuky', values.fat], ['z toho nasycené', values.saturated_fat], ['cukry', values.sugars], ['sůl', values.salt]]
      .filter(([, one]) => one != null).map(([name, one]) => `${name} ${number(one)}\u00a0g${name === 'tuky' && values.fat_high > one ? ` (možná až ${number(values.fat_high)}\u00a0g)` : ''}`).join(', ');
    fill(facts,
      eaten && h('dl', { class: 'values' }, value('Energie', kcal(eaten.kcal)), value('Bílkoviny', grams(eaten.protein)), value('Sacharidy', grams(eaten.carbs))),
      h('p', { class: 'hint' }, `${inHundred(unit).replace('ve', 'Ve')}: ${inside}.`),
      source === 'own_food' ? h('p', { class: 'hint' }, 'Hodnoty z tvých vlastních potravin. ', h('a', { href: packageAddress(key) }, 'Upravit'))
        : doubts.length === 0 && h('p', { class: 'hint' }, 'Nesedí to s obalem? ', h('a', { href: packageAddress(key) }, 'Opravit podle obalu')),
      credit && creditLine(credit));
  };

  // ── the rest of the screen ────────────────────────────────────────────

  const drawTop = ({ answer, moment, created, taken }) => {
    const shown = answer?.product;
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

  const back = () => h('a', { class: 'button', href: homeOf(job()) }, 'Zpět');
  const toPhoto = () => job().small && analyses.available && h('button', { type: 'button', class: 'other', 'data-focus': 'analyse', onclick: analyse }, 'Rozebrat fotku');
  /** After a photo its place is where the photo had "Zapsat", for the finger that is on its way. What comes over it says what it does. */
  const drawBar = (main) => {
    const other = toPhoto();
    bar.classList.toggle('with-photo', Boolean(other));
    fill(bar, other && main, back(), other || main);
  };
  const byPackage = () => h('a', { class: 'button primary', href: packageAddress(key) }, 'Doplnit podle obalu');
  const byLabel = () => analyses.available && h('button', { type: 'button', onclick: () => photograph(true) }, 'Vyfotit tabulku');
  const again = (text = 'Zkusit znovu') => h('button', { type: 'button', onclick: () => lookAgain(key) }, text);

  /** On its way: nothing is known but the digits. */
  const drawWaiting = ({ state, problem, slow, kept }) => {
    fill(body,
      state === 'refused' ? status('avoid', problem)
        : problem ? status('sending', `Čeká na signál.${kept ? ' Kód je uložený, výrobek' : ' Výrobek'} se zjistí sám.`)
          : status('waiting', slow ? 'Trvá to déle než obvykle…' : 'Hledá se výrobek…'),
      !kept ? h('p', {}, 'Telefon nemá místo, kód se do něj neuložil. Nech aplikaci otevřenou, nebo jídlo ', h('a', { href: `#/novy/${job().moment.date}` }, 'zapiš hned ručně'), '.')
        : state !== 'refused' && (problem || slow) && h('p', { class: 'hint' }, 'Můžeš to zavřít, kód najdeš na dnešku.'),
      (state === 'refused' || problem || slow) && h('div', { class: 'actions' }, state === 'refused'
        ? h('a', { class: 'button', href: `#/novy/${job().moment.date}` }, 'Zapsat ručně')
        : h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Zkusit teď')));
    drawBar(null);
  };

  /** Not known, or not enough to count with. */
  const drawUnknown = ({ state, message, product: shown }) => {
    const passing = ['busy', 'unavailable'].includes(state);
    const isShops = state === 'shop_code';
    fill(body,
      status('missing', tied(message ?? 'O výrobku chybí některé hodnoty.')),
      shown?.doubts.map(({ message: why }) => h('p', {}, tied(why))),
      isShops
        ? analyses.available && !job().small && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: () => photograph(false) }, 'Vyfotit jídlo'))
        : h('div', { class: 'actions' }, passing && again(), byLabel()),
      shown?.credit && creditLine(shown.credit));
    drawBar(!isShops && byPackage());
  };

  let drawn = '';
  const draw = () => {
    const shown = job();
    if (!shown || signal.aborted) return;
    const { answer, state, offered } = shown;
    if (isComplete(answer) && !wish) {
      const { product: { flags: known, flags_from: from }, amount } = answer;
      wish = {
        amount: shown.wish?.amount ?? (isUnmeasured(answer.product, amount) ? NaN : amount.value),
        // In an own food they were said for ever.
        flags: from === 'own_food' ? undefined : shown.wish?.flags ?? (from === 'asked' ? known : undefined),
      };
      // It was chosen before this answer came.
      if (isEatable() && !fits(answer)) queueMicrotask(refresh);
    }
    const shape = JSON.stringify([shown, wish, refusal, offline]);
    if (shape === drawn) return;
    drawn = shape;
    drawTop(shown);
    const complete = state === 'answered' && isComplete(answer);
    for (const part of [quantity, verdict, effect, facts]) part.hidden = !complete;
    body.hidden = complete;
    if (complete) {
      drawQuantity(answer, offered ?? answer.amount);
      drawFlags(answer);
      drawVerdict(answer);
      drawFacts(answer);
      drawBar(h('button', { type: 'button', class: 'primary', 'data-focus': 'write', onclick: write }, toPhoto() ? 'Zapsat výrobek' : 'Zapsat'));
    } else {
      wish = null;
      flags = null;
      flagsPart.hidden = true;
      fill(quantity);
      if (state === 'answered') drawUnknown(answer);
      else drawWaiting(shown);
    }
    fill(end, isKept(shown) && h('button', { type: 'button', class: 'link danger', onclick: throwAway }, 'Zahodit'));
  };

  /** What is wanted now is judged again, also from time to time: the day may have changed. */
  const refresh = refreshing(async () => {
    const asked = job();
    if (!asked || asked.state !== 'answered' || !isComplete(asked.answer) || !isEatable() || refusal) return 'settled';
    const { signal: cancelled } = asking = new AbortController();
    try {
      const fresh = await judge(asked, wish, cancelled);
      // Something else is wanted meanwhile, and asked about.
      if (signal.aborted || cancelled.aborted || !job()) return 'settled';
      offline = false;
      refusal = null;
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

  queue.addEventListener('change', draw, { signal });
  signal.addEventListener('abort', () => {
    clearTimeout(typing);
    asking?.abort();
    if (!location.hash.startsWith(`#/kod/${key}`)) leaveScan(key);
  });
  draw();
  if (job().waited || Date.now() - job().created > FRESH_MS || !isFresh(job().answer ?? {})) refresh();
  return element;
}

/** Which values each doubt is about; about the fat its upper estimate says it. */
const DOUBTED = { kj_as_kcal: ['kcal'], energy: ['kcal'], parts: ['carbs'], per_serving: ['kcal', 'protein', 'carbs', 'fat'] };
/** {name: hint} of the values that have to be read from the package. */
function doubtedValues({ per_100: values, doubts }) {
  const names = new Set(doubts.flatMap(({ code }) => DOUBTED[code] ?? []));
  if (values.fat_high > values.fat) names.add('fat');
  return Object.fromEntries([...names].filter((name) => values[name] !== null).map((name) => {
    const text = `${number(values[name])}\u00a0${name === 'kcal' ? 'kcal' : 'g'}`;
    const most = name === 'fat' && values.fat_high > values.fat ? `, možná až ${number(values.fat_high)}\u00a0g` : '';
    return [name, `Nejisté: ${text}${most}. Opiš to z obalu.`];
  }));
}

/** "Doplnit podle obalu": an own food that the code finds from then on. */
export async function packageForm({ key, guard, signal }) {
  await Promise.all([ready(), meetPerson()]);
  const job = scanOf(key);
  if (!job) return gone();
  const shown = job.answer?.product;
  const address = `#/kod/${key}`;
  // Each letter costs a write, so they come together.
  let typed = job.typed ?? null;
  let timer = 0;
  const keepNow = () => {
    clearTimeout(timer);
    timer = 0;
    return keepTyped(key, typed);
  };
  const flush = () => { if (timer) keepNow(); };
  document.addEventListener('visibilitychange', () => { if (document.hidden) flush(); }, { signal });
  signal.addEventListener('abort', flush);
  return foodForm({
    heading: shown?.food ? 'Upravit potravinu' : shown ? 'Doplnit podle obalu' : 'Hodnoty z obalu',
    intro: h('p', { class: 'hint' }, `Opiš hodnoty z tabulky na obalu. Uloží se mezi vlastní potraviny a příště je najde kód ${job.barcode}.`),
    stored: shown?.food ?? null,
    start: shown && (shown.food ?? { name: shown.name, per_100: shown.per_100, unit: shown.unit, flags: shown.flags }),
    doubted: shown && !shown.food ? doubtedValues(shown) : {},
    code: job.barcode,
    typed,
    keep: (texts) => {
      typed = texts;
      clearTimeout(timer);
      if (texts) timer = setTimeout(keepNow, PAUSE_MS);
      else keepNow();
    },
    guard,
    back: address,
    saved: async (leave) => {
      clearTimeout(timer);
      timer = 0;
      await lookAgain(key);
      leave(address, 'Uloženo mezi vlastní potraviny.');
    },
  }).element;
}
