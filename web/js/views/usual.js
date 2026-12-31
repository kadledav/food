// "Jako obvykle": the meal that is nearly always eaten at this time of day
// stands on today and one tap writes it. Nothing is ever written by itself,
// and what may not suit is shown first.

import * as api from '../api.js';
import { cancel, fill, h, sheet } from '../dom.js';
import { gramsLeft, now } from '../format.js';
import { holds, noJudgement, uncountedWords } from '../holding.js';
import { status } from '../parts.js';
import { MEAL_JOBS, unsent } from '../queue.js';
import { withJobs } from '../reckoning.js';
import { likely, mealPart } from '../repertoire.js';
import { withoutWords } from '../unknowns.js';
import { advice, askingAdvice, isOnlyAsking, leftNow, shortAdvice } from '../verdict.js';
import { kindAt } from '../when.js';
import { about, helpingAddress, isDoubtful, write } from './again.js';

/** Not sooner is the server asked again about the same meal. */
const PAUSE_MS = 10_000;

/** Is some meal of this kind on the day, or on its way there? What was taken back is not. */
function isEaten(kind, day) {
  const jobs = unsent(...MEAL_JOBS, 'takeback');
  return withJobs(day, jobs).day.entries.some(({ meal }) => meal === kind)
    || jobs.some(({ kind: what, moment }) => what !== 'takeback' && moment.date === day.date && (moment.meal || kindAt(moment.time)) === kind);
}

/** The usual meal of the present time with its `kind`, null without one or when something is written already. */
function usualNow(day) {
  const { date, time } = now();
  if (day.date !== date) return null;
  const kind = kindAt(time);
  const meal = likely(time).find(({ usual }) => usual.includes(kind));
  return meal && !isEaten(kind, day) ? { ...meal, kind } : null;
}

/** What it would do to today, by the server. */
const judge = ({ own, portion, source }) => (own === null ? api.repeated(source.entry, now()) : mealPart(own, { portion, ...now() }));

/** {meal, at, answer}: `answer` is null until it comes. */
const nothing = { meal: null, at: 0, answer: null };

/** Without a signal, before the phone knows anything of the day: most likely nothing was eaten yet. */
const blank = (date) => ({ date, entries: [], meals: [], totals: {}, diet: null, energy: null });

/** What is known here without the server. */
const doubt = ({ unknown }) => (unknown ? 'něco v\u00a0tom není započítané' : 'víc tuku, než se teď vejde');

/**
 * Returns a function that gives the row for the day `date`, or null. It gets
 * what is known of that day, and whether the server cannot be reached. `redraw`
 * is called when the server has said how the meal suits.
 */
export function usualRow(date, redraw, signal) {
  let asked = nothing;
  let drawn = null;

  const verdictOf = (meal) => {
    const same = asked.meal === meal.title;
    if (same && asked.answer && holds(asked.at, date)) return asked.answer;
    if (!same || Date.now() - asked.at > PAUSE_MS) {
      const mine = { meal: meal.title, at: Date.now(), answer: null };
      asked = mine;
      judge(meal).then((answer) => {
        mine.answer = answer;
        if (mine === asked && !signal.aborted) redraw();
      }).catch((problem) => {
        // The row stays without it: it is only an offer.
        if (!(problem instanceof api.ApiError)) throw problem;
      });
    }
    return null;
  };

  return (known, isOffline) => {
    const day = known ?? (isOffline ? blank(date) : null);
    const meal = day && usualNow(day);
    if (!meal) return null;
    const isDoubted = isDoubtful(meal, null);
    const answer = isDoubted ? verdictOf(meal) : null;
    // Which one it is stands on the same screen.
    const isPartial = uncountedWords(date) !== null;
    const shape = JSON.stringify([meal, isDoubted, answer?.verdict, isPartial]);
    // The same element: a tap may be just happening.
    if (drawn?.shape === shape) return drawn.element;
    const element = h('div', { class: 'usual' },
      h('p', {},
        h('small', {}, 'Jako obvykle'),
        h('strong', {}, meal.title),
        h('small', {}, about(meal)),
        isDoubted && (answer?.verdict ? shortAdvice({ verdict: answer.verdict, flags: answer.flags ?? answer.meal?.flags ?? null }, isPartial) : h('small', {}, doubt(meal)))),
      h('button', { type: 'button', 'aria-label': `${isDoubted ? 'Ukázat' : 'Zapsat'} ${meal.title}`, 'data-focus': 'usual', onclick: () => (isDoubted ? show(meal) : eat(meal)) }, isDoubted ? 'Ukázat' : 'Zapsat'));
    drawn = { shape, element };
    return element;
  };
}

/** As the kind of meal it was offered for, also when the next one has just begun. */
const eat = ({ helping, ...meal }) => write({ ...(helping ?? meal), kind: meal.kind }, null);

/** One of the own meals has its screen, with other amounts of it. */
function show(meal) {
  if (meal.own === null) return look(meal);
  location.hash = helpingAddress(meal.own, 'today');
  return undefined;
}

/** What it would do to today, before it is written. */
function look(meal) {
  const body = h('div', { class: 'usual-look', role: 'status' });
  const at = Date.now();
  let answer = null;
  let offline = false;
  const draw = () => {
    const { date } = now();
    const verdict = answer && holds(at, date) ? answer.verdict : null;
    const left = verdict && answer.after.fat;
    const partial = uncountedWords(date);
    const most = answer?.verdict && leftNow(answer.diet, partial?.isMeal);
    fill(body,
      verdict ? (isOnlyAsking(verdict) ? askingAdvice(partial !== null) : advice(answer, partial !== null))
        : h('div', { class: 'advice' }, status('waiting', noJudgement({ at: undefined, date, offline }))),
      // The way there is only to close this.
      partial && status('missing', partial.what),
      h('p', {}, h('strong', {}, about(meal))),
      answer && withoutWords(answer.unknown) && h('p', {}, withoutWords(answer.unknown)),
      verdict && most && h('p', {}, most),
      left > 0 && h('p', {}, `Pak dnes zbude ${left >= 1 && (answer.unknown.length > 0 || answer.diet.missing > 0 || partial?.isMeal) ? 'nejvýš ' : ''}${gramsLeft(left)} tuku.`));
  };
  draw();
  judge(meal).then((found) => { answer = found; draw(); }).catch((problem) => {
    if (!(problem instanceof api.ApiError)) throw problem;
    offline = true;
    draw();
  });
  return sheet(meal.title, (close) => [
    body,
    h('div', { class: 'actions' },
      h('button', { type: 'button', class: 'primary', onclick: () => { close(); return eat(meal); } }, 'Zapsat')),
    cancel(close),
  ]);
}
