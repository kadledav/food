// How much of a recipe: a portion, a half more or by weight, with the look at
// what it does to today before it is eaten.

import * as api from '../api.js';
import { fill, h, notice } from '../dom.js';
import { energyEffect, watched } from '../energy.js';
import { amount as amountInput, numberOf } from '../form.js';
import { grams, gramsOf, kcal, named, now, number, plural, roundedDown, tied, typed } from '../format.js';
import { holds, noJudgement, uncountedWords, watchHolding, withUncounted } from '../holding.js';
import { balance, eatenFat, impact, status } from '../parts.js';
import { fatLimits, meetPerson, onDiet } from '../person.js';
import { isSame, MOST_PORTIONS, ofPortion, portionChoices, portionName } from '../portion.js';
import { withFood } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { helpingOf, isRecipe, lastPortion, loadRepertoire, mealPart, ownMeal, portionGrams } from '../repertoire.js';
import { seen } from '../seen.js';
import { steady } from '../touch.js';
import { withoutWords } from '../unknowns.js';
import { advice, askingAdvice, fitting, isOnlyAsking, leftNow } from '../verdict.js';
import { write } from './again.js';
import { uncounted } from './uncounted.js';

const PAUSE_MS = 500;
/** The server takes no more of one food. */
const MOST_GRAMS = 5000;

/** `from` is where it was opened from: `novy` for a recipe that was just saved, `co-si-dat`, `dnes` for the usual one of today, else a day or null. */
export async function helping({ id, from, session, signal }) {
  const isNew = from === 'novy';
  const isSuggested = from === 'co-si-dat';
  const isUsual = from === 'dnes';
  const today = () => session().today;
  const date = from && !isNew && !isSuggested && !isUsual ? from : null;
  const isToday = () => date === null || date === today();
  const back = isNew || isUsual ? '#/' : isSuggested ? '#/co-si-dat' : `#/znovu${date ? `/${date}` : ''}`;
  if (!ownMeal(id)) await loadRepertoire();
  let meal = ownMeal(id);
  if (!meal) throw new api.ApiError('Tohle jídlo už mezi tvými není.', 404);
  // For the limits; without a signal the last known ones stay.
  meetPerson().catch((problem) => { if (!(problem instanceof api.ApiError)) throw problem; });

  /** What a tap is about: a finger holds the drawing, and another phone may have changed the recipe. */
  const drawnMeal = seen(() => JSON.stringify([meal.title, meal.portions, portionGrams(meal), meal.per_portion]), 'Tohle jídlo se mezitím změnilo. Tady je, jak vypadá teď.');

  /** How many portions, NaN for a weight that makes no sense. */
  let portion = isNew ? 1 : lastPortion(meal);
  /** What the server said about each amount: {answer, at} by the portion. */
  const answers = new Map();
  let offline = false;
  const judged = () => {
    const known = answers.get(portion);
    return isToday() && known && holds(known.at, today()) ? known.answer : null;
  };
  const isEatable = () => portion > 0 && portion <= MOST_PORTIONS;
  const weight = () => portionGrams(meal);

  const top = h('div', {});
  const quantity = h('section', {});
  const verdict = h('div', { class: 'answer-body', role: 'status' });
  const effect = h('div', { class: 'answer-body' });
  const lighter = h('div', { class: 'answer-body' });
  const bar = h('nav', { class: 'bar answer-bar', 'aria-label': 'Co dál' },
    h('a', { class: 'button', href: back }, isNew ? 'Teď ne' : 'Zpět'),
    h('button', { type: 'button', class: 'primary', onclick: () => eat() }, 'Zapsat'));
  const element = h('article', { class: 'answer product helping' }, top, quantity, verdict, effect, lighter, bar);

  const eat = async () => {
    drawnMeal.tapped((one, other) => one === other);
    if (!isEatable()) {
      own.focus();
      return;
    }
    await write(helpingOf(meal, portion), date);
  };

  // ── how much ──────────────────────────────────────────────────────────

  const own = amountInput('helping-grams', NaN, { unit: 'g' });
  let typing = 0;
  const want = (chosen) => {
    clearTimeout(typing);
    portion = chosen;
    draw();
    refresh();
  };
  const choices = h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' });
  const room = h('div', { id: 'helping-room' });
  own.setAttribute('aria-describedby', room.id);
  const take = (chosen) => {
    own.value = weight() === null ? '' : typed(Math.round(chosen * weight()));
    want(chosen);
  };
  own.addEventListener('input', () => {
    clearTimeout(typing);
    const value = numberOf(own);
    portion = value > 0 && value <= MOST_GRAMS ? value / weight() : NaN;
    draw();
    typing = setTimeout(refresh, PAUSE_MS);
  });
  const drawQuantity = () => {
    const answer = judged();
    // How much fits nobody can say when something of today is not counted.
    const isPartial = uncountedWords(today()) !== null;
    const part = isPartial ? null : answer?.verdict?.portion;
    const last = lastPortion(meal);
    const offered = portionChoices(last, part ? part * portion : null);
    // An amount from the time when the pot was weighed: what is going to be written must be seen.
    if (weight() === null && !offered.some(({ size }) => isSame(size, last))) offered.push({ size: last, label: number(last), name: portionName(last) });
    fill(choices, offered.map(({ size, label, name }) => h('button', {
      type: 'button', 'aria-label': name, 'aria-pressed': String(isSame(size, portion)), 'data-focus': `helping-${size}`, onclick: () => take(size),
    }, label)));
    if (weight() === null) {
      fill(room, !isPartial && answer?.verdict && fitting(answer.verdict, portion) && h('p', { class: 'fitting' }, fitting(answer.verdict, portion)));
      return;
    }
    // The server says how much of such food fits, but nobody can take more than there is.
    const fits = isPartial || answer?.most == null ? 0 : roundedDown(answer.most);
    const most = fits < meal.portions * weight() ? fits : 0;
    own.setAttribute('aria-invalid', String(!isEatable()));
    if (!isEatable()) fill(room, h('p', { class: 'error', role: 'alert' }, `Napiš 1 až ${number(Math.min(MOST_GRAMS, MOST_PORTIONS * weight()))}\u00a0g.`));
    // Next to a judgement that all is well it would be only a noise.
    else fill(room, most > 0 && most < portion * weight() && h('p', { class: 'fitting' }, `Vejde se nejvýš asi ${grams(most)}.`,
      h('button', { type: 'button', class: 'link', 'data-focus': 'most', onclick: () => { own.value = typed(most); want(most / weight()); } }, 'Vzít tolik')));
  };
  const drawTop = steady(() => {
    fill(top, h('div', { class: 'heading' }, h('h1', {}, tied(meal.title)), h('a', { class: 'button link', href: `#/moje/${id}` }, isRecipe(meal) ? 'Upravit recept' : 'Upravit')),
      h('p', { class: 'hint' }, [isNew && 'Uloženo.', isRecipe(meal) && `Hrnec na ${plural(meal.portions, 'porci', 'porce', 'porcí')}${weight() === null ? '' : `, jedna váží ${grams(weight())}`}.`].filter(Boolean).join(' ')));
    fill(quantity, h('h2', {}, 'Kolik'), choices,
      weight() !== null && h('div', { class: 'own-amount' }, h('label', { for: own.id }, 'Podle váhy'), h('span', { class: 'item-grams' }, own, h('span', { 'aria-hidden': 'true' }, 'g'))),
      room);
  }, signal);

  // ── is it all right ───────────────────────────────────────────────────

  const drawEffect = (totals, answer) => {
    // What is in no sum makes both what it has and what is left only a bound.
    const isPartly = meal.unknown.length > 0;
    const known = (part) => part && { ...part, missing: part.missing + meal.unknown.length };
    const after = answer && withUncounted(withFood({ totals: {}, meals: [], diet: known(answer.diet), energy: known(answer.energy) }, { totals }), today());
    const spent = after && watched(after);
    const fat = h('strong', {}, `${eatenFat(totals, isPartly, fatLimits()?.meal)} tuku`);
    const energy = spent && energyEffect(totals, spent, { isPartly });
    if (!answer?.diet) {
      const least = isPartly ? 'nejméně ' : '';
      fill(effect,
        h('p', { class: 'answer-energy' }, onDiet() ? [fat, ` ${least}${kcal(totals.kcal)}`] : [h('strong', {}, `${least}${kcal(totals.kcal)}`), ` ${eatenFat(totals, isPartly)} tuku`]),
        energy);
      return;
    }
    const { over, text, bound } = balance(after.diet);
    fill(effect,
      impact(after.diet, totals.fat_high, fat, over ? `pak budeš dnes ${bound}${text} přes limit.` : `pak dnes zbude ${bound}${text}.`),
      energy);
  };

  const drawLighter = (answer) => {
    const less = answer?.lighter;
    fill(lighter, less && h('section', { class: 'lighter' },
      h('h2', {}, 'Příště lehčí'),
      h('p', {}, `Nejvíc tuku${less.incomplete ? ' ze\u00a0známého' : ''} přináší ${named(less.name)}, ${gramsOf(less.fat_high, Math.round(answer.totals.fat_high))}. `
        + `S\u00a0polovinou by to bylo ${grams(less.half.totals.fat_high)}, bez\u00a0toho úplně ${grams(less.without.totals.fat_high)}.`)));
  };

  const draw = steady(() => {
    drawnMeal.draw();
    drawQuantity();
    if (!isEatable()) {
      for (const part of [verdict, effect, lighter]) fill(part);
      return;
    }
    const answer = judged();
    const height = verdict.offsetHeight;
    verdict.style.minHeight = answer || offline ? '' : `${height}px`;
    const partial = onDiet() && isToday() && uncounted(today());
    const left = answer?.verdict && leftNow(answer.diet, uncountedWords(today())?.isMeal);
    fill(verdict,
      answer?.verdict && (isOnlyAsking(answer.verdict) ? askingAdvice(Boolean(partial)) : advice(answer, Boolean(partial))),
      onDiet() && !answer && isToday() && h('div', { class: 'advice' }, status('waiting', noJudgement({ at: answers.get(portion)?.at, date: today(), offline }))),
      partial,
      withoutWords(meal.unknown) && h('p', { class: 'fitting' }, withoutWords(meal.unknown)),
      left && h('p', { class: 'fitting' }, left));
    drawEffect(answer?.totals ?? ofPortion(meal.per_portion, portion), answer);
    drawLighter(answer);
  }, signal);

  const refresh = refreshing(async () => {
    const asked = portion;
    if (!isToday() || !isEatable()) return 'settled';
    const at = Date.now();
    try {
      const answer = await mealPart(id, { portion: asked, ...now() });
      if (signal.aborted) return 'settled';
      offline = false;
      if (answer.meal.revision !== meal.revision) {
        answers.clear();
        meal = ownMeal(id) ?? answer.meal;
        drawTop();
      }
      answers.set(asked, { answer, at });
    } catch (problem) {
      if (problem.status === 404) {
        location.replace('#/znovu');
        notice('Tohle jídlo už mezi tvými není.');
        return 'settled';
      }
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    if (!signal.aborted) draw();
    return offline ? 'offline' : 'settled';
  }, signal);

  watchHolding(() => judged() !== null, { draw, ask: refresh }, signal);
  signal.addEventListener('abort', () => clearTimeout(typing));
  if (weight() !== null) own.value = typed(Math.round(portion * weight()));
  drawTop();
  draw();
  refresh();
  return element;
}
