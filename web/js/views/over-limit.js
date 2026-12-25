// A warning while a meal is being put together: it goes over a limit of fat.
// There is no other side of it: when it says nothing, nobody has said that it fits.

import { ApiError } from '../api.js';
import * as diary from '../diary.js';
import { announce, fill, h, icon } from '../dom.js';
import { overLimits } from '../fitting.js';
import { now } from '../format.js';
import { fatLimits } from '../person.js';
import { OVER, overWords } from '../verdict.js';

/** So long after the last change it is read aloud, or the day is asked for: not at every key. */
const PAUSE_MS = 900;

/** Loads what the day has already, if the limits need it. Without an answer it is as the phone knows it. */
export async function meetDay(date) {
  if (!date || !fatLimits() || diary.isCurrent(date)) return;
  await diary.loadDay(date, now().date).catch((problem) => { if (!(problem instanceof ApiError)) throw problem; });
}

/**
 * `eaten` {moment, without, isDayKnown} says about the meal what `overLimits` wants to know, `moment` and `isDayKnown` are
 * functions. Returns {element, short, judge}: `element` says it with the numbers, `short` stands by the button, so that
 * nobody saves without having seen it, and `judge(parts, isPartly)` takes what is in it now, as from `itemsField`.
 */
export function overLimit({ moment, without = null, isDayKnown = () => true }) {
  const element = h('div', { class: 'over-limit' });
  // A screen reader has it from the other one.
  const short = h('p', { class: 'over-short', 'aria-hidden': 'true', hidden: true });
  let last = [[], false];
  let said = '';
  let speaking = 0;
  let asked = moment().date;
  let asking = 0;

  /** Another day was chosen. */
  const follow = () => {
    const { date } = moment();
    if (date === asked) return;
    asked = date;
    clearTimeout(asking);
    asking = setTimeout(() => { if (element.isConnected) meetDay(date).then(draw); }, PAUSE_MS / 3);
  };
  const say = (text) => {
    if (text === said) return;
    said = text;
    clearTimeout(speaking);
    if (text) speaking = setTimeout(() => { if (element.isConnected) announce(text); }, PAUSE_MS);
  };
  const draw = () => {
    const [parts, isPartly] = last;
    // What is not filled in can only add to it.
    const known = parts.filter(({ fat, fat_high: high }) => Number.isFinite(fat) && Number.isFinite(high));
    const sum = (name) => known.reduce((before, part) => before + part[name], 0);
    const food = { fat: sum('fat'), fat_high: sum('fat_high') };
    const over = known.length > 0 ? overLimits(food, moment(), { without, isDayKnown: isDayKnown() }) : null;
    const text = over ? overWords(over, food, fatLimits(), isPartly || known.length < parts.length) : '';
    fill(element, over && h('p', { class: `verdict ${over.level}` }, icon(over.level), h('span', {}, text)));
    short.hidden = !over;
    fill(short, over && h('span', { class: `verdict ${over.level}` }, icon(over.level), h('strong', {}, OVER)));
    // Once there it keeps its place: what is below must not jump back while a number is being typed.
    if (over) element.style.minHeight = `${element.getBoundingClientRect().height}px`;
    say(text);
  };
  return {
    element,
    short,
    judge: (parts, isPartly) => {
      last = [parts, isPartly];
      follow();
      draw();
    },
  };
}
