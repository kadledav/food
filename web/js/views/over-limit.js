// A warning while a meal is being put together: it goes over a limit of fat.
// There is no other side of it: when it says nothing, nobody has said that it fits.

import { ApiError } from '../api.js';
import * as diary from '../diary.js';
import { announce, fill, h, icon } from '../dom.js';
import { overLimits } from '../fitting.js';
import { now } from '../format.js';
import { fatLimits } from '../person.js';
import { refreshing } from '../refresh.js';
import { OVER, overWords } from '../verdict.js';

/** So long after the last change it is read aloud: not at every key. */
const PAUSE_MS = 900;
/** So long after another day was chosen it is asked for: the keys of a date go over many. */
const DAY_MS = 300;

/** Reads the day `date` now and as often as any screen does, until `signal`; `came` is called after each answer. */
function followDay(date, came, signal) {
  refreshing(async () => {
    try {
      const { entries } = await diary.loadDay(date, now().date);
      came();
      return entries.some(diary.isWaiting) ? 'waiting' : 'settled';
    } catch (problem) {
      // Then it is as the phone knows it. Of the end of the login tells the saving, not a form that is being filled in.
      if (!(problem instanceof ApiError)) throw problem;
      return 'offline';
    }
  }, signal)();
}

/**
 * `moment()` says when the meal was eaten, `isOwn(entry)` whether an entry of the diary is this very meal, `signal` ends
 * with the screen. Returns {element, short, judge}: `element` says it with the numbers, `short` stands by the button, so that
 * nobody saves without having seen it, and `judge(parts, isPartly)` takes what is in it now, as from `itemsField`.
 * Nothing waits for the day: until it comes, it goes by what the phone knows of it, and by the food itself.
 */
export function overLimit({ moment, isOwn, signal }) {
  const element = h('div', { class: 'over-limit' });
  const sign = h('span', {});
  // Its words are always there, so that the bar can be measured with them (viewport.js).
  const short = h('p', { class: 'over-short', hidden: true, 'data-comes': '' }, sign);
  let last = [[], false];
  let said = '';
  let speaking = 0;
  /** The day that is followed, and what ends that. */
  let followed = null;
  let following = new AbortController();
  let asking = 0;
  signal.addEventListener('abort', () => {
    clearTimeout(asking);
    following.abort();
  });

  const follow = (pause) => {
    const { date } = moment();
    if (date === followed || signal.aborted) return;
    followed = date;
    clearTimeout(asking);
    following.abort();
    if (!date || !fatLimits()) return;
    following = new AbortController();
    const { signal: ended } = following;
    asking = setTimeout(() => followDay(date, draw, ended), pause);
  };
  const say = (text) => {
    if (text === said) return;
    said = text;
    clearTimeout(speaking);
    if (text) speaking = setTimeout(() => { if (element.isConnected) announce(text); }, PAUSE_MS);
  };
  const mark = (level) => {
    sign.className = `verdict ${level}`;
    fill(sign, icon(level), h('strong', {}, OVER));
  };
  const draw = () => {
    const [parts, isPartly] = last;
    // What is not filled in, or makes no sense, can only add to it.
    const known = parts.filter(({ fat, fat_high: high }) => fat >= 0 && high >= 0);
    const over = known.length > 0 ? overLimits(known, moment(), isOwn) : null;
    const text = over ? overWords(over, fatLimits(), isPartly || known.length < parts.length) : '';
    fill(element, over && h('p', { class: `verdict ${over.level}` }, icon(over.level), h('span', {}, text)));
    short.hidden = !over;
    if (over) mark(over.level);
    // Once there it keeps its place: a page that gets shorter would jump when it is scrolled to its end.
    if (over) element.style.minHeight = `${element.getBoundingClientRect().height}px`;
    say(text);
  };
  mark('careful');
  follow(0);
  return {
    element,
    short,
    judge: (parts, isPartly) => {
      last = [parts, isPartly];
      follow(DAY_MS);
      draw();
    },
  };
}
