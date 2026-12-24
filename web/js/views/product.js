// A scanned product: what it is, whether it is all right and how much of it,
// one tap to write it down. Every other answer has its sentence and a way on.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { energyEffect, watched } from '../energy.js';
import { flagsField } from '../flags.js';
import { amount as amountInput, numberOf } from '../form.js';
import { fullDay, grams, inHundred, kcal, measure, momentOf, now, number, roundedDown, said, tied } from '../format.js';
import { balance, fatRange, impact, status } from '../parts.js';
import { meetPerson } from '../person.js';
import { scaled } from '../portion.js';
import { queue, ready, tryAgain } from '../queue.js';
import { withFood } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { forgetScan, isKept, judge, keepAnswer, leaveScan, lookAgain, moveScan, reopen, scanName, scanOf, toCapture, writeScan } from '../scans.js';
import { unsentThumbnail } from '../unsent.js';
import { advice, askingAdvice, doubtedAdvice, isOnlyAsking, mealSoFar } from '../verdict.js';
import { changeWhen } from '../when.js';
import { photographInstead } from './capturing.js';
import { foodForm } from './foods.js';

/** A quick answer needs no word about the waiting. */
const PATIENCE_MS = 1000;
/** So long after the last digit another amount is judged. */
const PAUSE_MS = 500;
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

/** Both numbers when the fat is doubted: the one on the paper may be wrong. */
const fatWords = (item, limits) => (item.fat_high > item.fat ? `${grams(item.fat)}, možná až ${grams(item.fat_high, limits?.meal)}` : fatRange(item, limits));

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
  let late = false;
  let offline = false;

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

  /** The answer for what the person wants now, not for what they wanted before. */
  const fits = ({ amount, product: { flags, flags_from: from } }) => amount.value === wish.amount
    && (wish.flags === undefined || (from === 'asked' && [...flags].sort().join() === [...wish.flags].sort().join()));
  /** What would be written: for another amount than the server has judged it is only counted. */
  const item = () => {
    const { item: known } = job().answer;
    return known.grams === wish.amount ? known : { ...scaled([known], wish.amount / known.grams)[0], grams: wish.amount };
  };

  const write = async () => {
    if (!(wish.amount > 0)) {
      own.focus();
      notice('Napiš, kolik to bude.');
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
  const want = (changes) => {
    clearTimeout(typing);
    wish = { ...wish, ...changes };
    draw();
    refresh();
  };
  own.addEventListener('input', () => {
    clearTimeout(typing);
    const value = numberOf(own.value);
    wish = { ...wish, amount: value > 0 ? value : NaN };
    draw();
    if (value > 0) typing = setTimeout(refresh, PAUSE_MS);
  });
  const take = (value) => {
    own.value = String(value).replace('.', ',');
    want({ amount: value });
  };
  const choices = h('div', { class: 'choices amounts', role: 'group', 'aria-label': 'Kolik' });
  const most = h('div', {});
  const drawQuantity = ({ product: shown, most: limit }, offered) => {
    if (!quantity.hasChildNodes()) {
      own.value = wish.amount > 0 ? String(wish.amount).replace('.', ',') : '';
      fill(quantity, h('h2', {}, 'Kolik'), choices,
        h('div', { class: 'own-amount' }, h('label', { for: own.id }, isUnmeasured(shown, offered) ? 'Kolik toho bylo' : 'Jiné množství'), h('span', { class: 'item-grams' }, own, h('span', { 'aria-hidden': 'true' }, shown.unit))),
        most);
    }
    const said = (value) => measure({ grams: value, unit: shown.unit });
    fill(choices, amountsOf(shown, offered).map(({ label: name, value }) => h('button', {
      type: 'button', 'aria-pressed': String(value === wish.amount), 'data-focus': `amount-${value}`, onclick: () => take(value),
    }, h('strong', {}, said(value)), name && h('small', {}, name))));
    // With nothing left the verdict says why.
    const room = roundedDown(limit ?? 0);
    fill(most, room > 0 && h('p', { class: 'fitting' }, `Vejde se nejvýš asi ${said(room)}.`,
      wish.amount > limit && h('button', { type: 'button', class: 'link', 'data-focus': 'most', onclick: () => take(room) }, 'Vzít tolik')));
  };

  // ── is it all right ───────────────────────────────────────────────────

  const drawVerdict = (answer) => {
    const { product: { doubts }, verdict: judged, diet, energy } = answer;
    const warning = doubts.length > 0 && h('div', { class: 'doubts' },
      doubts.map(({ message }) => h('p', {}, tied(message))),
      h('a', { class: 'button', href: packageAddress(key) }, 'Opravit podle obalu'));
    if (!(wish.amount > 0)) {
      verdict.removeAttribute('aria-busy');
      fill(verdict, status('missing', 'Napiš, kolik to bude.'), warning);
      fill(effect);
      return;
    }
    const isJudged = fits(answer);
    if (!isJudged && !late && !offline) {
      // For a blink of an eye the last one stays, dimmed.
      for (const part of [verdict, effect]) part.setAttribute('aria-busy', 'true');
      return;
    }
    for (const part of [verdict, effect]) part.removeAttribute('aria-busy');
    const eaten = item();
    if (!diet) {
      fill(verdict, h('p', { class: 'answer-energy' }, h('strong', {}, kcal(eaten.kcal)), ` ${fatWords(eaten)} tuku`), warning);
      fill(effect);
      return;
    }
    const after = withFood({ totals: {}, meals: [], diet, energy }, { totals: eaten });
    const { over, text, bound } = balance(after.diet);
    const today = job().moment.date === now().date;
    const rest = over ? `${today ? 'pak budeš dnes' : 'ten den to pak je'} ${bound}${text} přes limit` : `pak ${today ? 'dnes' : 'ten den'} zbude ${bound}${text}`;
    const spent = watched(after);
    const isAsking = isJudged && judged && isOnlyAsking(judged);
    // The question stands right under what it is about, and stays there.
    if (isAsking && !flagsPart.hidden && flagsPart.previousElementSibling !== verdict) verdict.after(flagsPart);
    fill(verdict,
      isAsking ? askingAdvice() : isJudged && judged ? (warning ? doubtedAdvice : advice)({ verdict: judged }) : h('div', { class: 'advice' }, status('waiting', offline ? 'Verdikt pro tuhle volbu přijde se signálem.' : 'Verdikt se zjišťuje.')),
      warning,
      isJudged && judged && mealSoFar(judged) && h('p', { class: 'fitting' }, mealSoFar(judged)));
    fill(effect,
      impact(after.diet, eaten.fat_high, h('strong', {}, `${fatWords(eaten, diet.limits)} tuku`), `${rest}.`),
      spent && energyEffect(eaten, spent, { today }));
  };

  let flags = null;
  const drawFlags = ({ product: { flags: known, flags_from: from }, diet }) => {
    // In an own food they are said once for ever, and there they are changed.
    flagsPart.hidden = !diet || from === 'own_food';
    if (flagsPart.hidden || flags) return;
    flags = flagsField(known, { noneFirst: true, changed: () => want({ flags: flags.read() ?? undefined }) });
    fill(flagsPart, h('h2', {}, 'Je v tom něco z tohohle?'), from === 'last' && h('p', { class: 'hint' }, 'Jako minule. Když je to jinak, změň to.'), flags.element);
  };

  const drawFacts = ({ product: { per_100: values, unit, source, food, doubts, credit } }) => {
    const eaten = wish.amount > 0 && item();
    const value = (name, text) => h('div', {}, h('dt', {}, name), h('dd', {}, text));
    const inside = [['tuky', values.fat], ['z toho nasycené', values.saturated_fat], ['cukry', values.sugars], ['sůl', values.salt]]
      .filter(([, one]) => one != null).map(([name, one]) => `${name} ${number(one)}\u00a0g`).join(', ');
    fill(facts,
      eaten && h('dl', { class: 'values' }, value('Energie', kcal(eaten.kcal)), value('Bílkoviny', grams(eaten.protein)), value('Sacharidy', grams(eaten.carbs))),
      h('p', { class: 'hint' }, `${inHundred(unit).replace('ve', 'Ve')}: ${inside}.`),
      source === 'own_food' ? h('p', { class: 'hint' }, 'Hodnoty z tvých vlastních potravin. ', h('a', { href: `#/potraviny/${food.id}` }, 'Upravit'))
        : doubts.length === 0 && h('p', { class: 'hint' }, 'Nesedí to s obalem? ', h('a', { href: packageAddress(key) }, 'Opravit podle obalu')),
      credit && creditLine(credit));
  };

  // ── the rest of the screen ────────────────────────────────────────────

  const drawTop = ({ answer, moment, created }) => {
    const shown = answer?.product;
    const change = () => changeWhen(moment, async (chosen) => { await moveScan(job(), chosen); refresh(); });
    const about = [shown?.brand && !shown.name.includes(shown.brand) && shown.brand, shown && !isPrepared(shown) && shown.quantity].filter(Boolean).join(', ');
    fill(top, unsentThumbnail(job()),
      h('div', {},
        h('h1', {}, tied(scanName(job()))),
        about && h('p', {}, about),
        h('p', { class: 'capture-when' }, h('span', {}, moment.time ? said(moment, now().date) : `načteno ${said(momentOf(created), now().date)}`),
          h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: change }, 'Změnit čas'))));
  };

  const back = () => h('a', { class: 'button', href: homeOf(job()) }, 'Zpět');
  const toPhoto = () => job().small && analyses.available && h('button', { type: 'button', class: 'other', 'data-focus': 'analyse', onclick: analyse }, 'Rozebrat fotku');
  const byPackage = () => h('a', { class: 'button primary', href: packageAddress(key) }, 'Doplnit podle obalu');
  const byLabel = () => analyses.available && h('button', { type: 'button', onclick: () => photograph(true) }, 'Vyfotit tabulku');
  const again = (text = 'Zkusit znovu') => h('button', { type: 'button', onclick: () => lookAgain(key) }, text);

  /** On its way: nothing is known but the digits. */
  const drawWaiting = ({ state, problem, slow }) => {
    fill(body,
      state === 'refused' ? status('avoid', problem)
        : problem ? status('sending', 'Čeká na signál. Kód je uložený, výrobek se zjistí sám.')
          : status('waiting', slow ? 'Trvá to déle než obvykle…' : 'Hledá se výrobek…'),
      state !== 'refused' && (problem || slow) && h('p', { class: 'hint' }, 'Můžeš to zavřít, kód najdeš na dnešku.'),
      (state === 'refused' || problem || slow) && h('div', { class: 'actions' }, h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Zkusit teď')));
    fill(bar, back(), toPhoto());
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
    fill(bar, back(), toPhoto(), !isShops && byPackage());
  };

  let drawn = '';
  const draw = () => {
    const shown = job();
    if (!shown || signal.aborted) return;
    const { answer, state, offered } = shown;
    if (isComplete(answer) && !wish) wish = { amount: isUnmeasured(answer.product, answer.amount) ? NaN : answer.amount.value, flags: answer.product.flags_from === 'asked' ? answer.product.flags : undefined };
    const shape = JSON.stringify([shown, wish, late, offline]);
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
      fill(bar, back(), toPhoto(), h('button', { type: 'button', class: 'primary', 'data-focus': 'write', onclick: write }, 'Zapsat'));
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
    if (!asked || asked.state !== 'answered' || !isComplete(asked.answer) || !(wish?.amount > 0)) return 'settled';
    const patience = setTimeout(() => { late = true; draw(); }, PATIENCE_MS);
    try {
      const fresh = await judge(asked, wish);
      if (signal.aborted || !job()) return 'settled';
      offline = false;
      if (isComplete(fresh)) await keepAnswer(asked, fresh);
      else await lookAgain(key);
    } catch (problem) {
      if (signal.aborted) return 'settled';
      if (problem.status === 404) {
        // The server has forgotten it, so it has to be found again.
        await lookAgain(key);
        return 'settled';
      }
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      offline = true;
    } finally {
      clearTimeout(patience);
      late = false;
      draw();
    }
    return offline ? 'offline' : 'settled';
  }, signal);

  queue.addEventListener('change', draw, { signal });
  signal.addEventListener('abort', () => {
    clearTimeout(typing);
    if (!location.hash.startsWith(`#/kod/${key}`)) leaveScan(key);
  });
  draw();
  if (job().waited || Date.now() - job().created > 60_000) refresh();
  return element;
}

/** "Doplnit podle obalu": an own food that the code finds from then on. */
export async function packageForm({ key, guard }) {
  await Promise.all([ready(), meetPerson()]);
  const job = scanOf(key);
  if (!job) return gone();
  const shown = job.answer?.product;
  const address = `#/kod/${key}`;
  return foodForm({
    heading: shown && !shown.food ? 'Doplnit podle obalu' : 'Hodnoty z obalu',
    intro: h('p', { class: 'hint' }, `Opiš hodnoty z tabulky na obalu. Uloží se mezi vlastní potraviny a příště je najde kód ${job.barcode}.`),
    stored: shown?.food ?? null,
    start: shown && (shown.food ?? { name: shown.name, per_100: shown.per_100, unit: shown.unit, flags: shown.flags }),
    code: job.barcode,
    guard,
    back: address,
    saved: async (leave) => {
      await lookAgain(key);
      leave(address, 'Uloženo mezi vlastní potraviny.');
    },
  }).element;
}
