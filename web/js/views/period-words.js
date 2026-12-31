// What a week, a month and a quarter of "Přehled" say about their days. One
// rule for all of them: an average is only of whole days, next to it is on how
// many it stands, and of a day with a hole nobody says that it was a good one.
// The numbers are the server's.

import { number, outOf, plural } from '../format.js';

const days = (count) => plural(count, 'den', 'dny', 'dní');
/** So many whole days are not `enough` for the server. */
const FEW = ['Zapsaný celý není žádný den', 'Zapsaný celý je jen 1\u00a0den', 'Zapsané celé jsou jen 2\u00a0dny'];

/** That so many `complete` days out of `count` are too few for an average, empty when they are enough. */
export const fewWords = (complete, count) => (complete < FEW.length ? `${FEW[complete]} ${outOf(count)}, průměr by nic neřekl.` : '');

const UNKNOWN_DETAILS = { saturated_fat: null, sugars: null, salt: null };
/**
 * The average of some days {average, details}, null without any: the details
 * only of the days that say them, else they would look lower than they were.
 * An older answer has no `details`: then nobody knows them.
 */
export const averageOf = ({ average, details }) => average && { ...average, at_least: [], ...(details ?? UNKNOWN_DETAILS) };

/** The fat of `one` day or average: the upper estimate where a limit is watched. */
export const fatOf = (one, limit) => (limit === null ? one.fat : one.fat_high);

/**
 * What the fat is compared with, {value, text}: the limit of the diet, or else
 * the target, null without both. More than a target is no fault, so only the
 * limit can be exceeded.
 */
export function fatAim({ fat_limit: limit, target }) {
  const most = limit ?? target?.fat ?? null;
  return most === null ? null : { value: most, text: `${limit === null ? 'cíl' : 'limit'} ${number(most)}\u00a0g` };
}

/** Of a day with something missing nobody knows whether it was within the limit. */
const isUnsure = ({ written, complete }) => written > complete;

/** How many days were over the limit, in one week of many. */
export const overDays = (week) => (isUnsure(week) && week.written > 1
  ? `přes limit nejméně ${days(week.over)} ${outOf(week.written)} zapsaných` : `přes limit ${days(week.over)}`);

function overWords(all) {
  const { written, complete, over } = all;
  if (over > 0 && written === 1) return 'Přes limit byl jediný zapsaný den.';
  if (over > 0) return `Přes limit ${over === 1 ? 'byl' : over < 5 ? 'byly' : 'bylo'} ${isUnsure(all) ? 'nejméně ' : ''}${days(over)} ${outOf(written)} zapsaných.`;
  if (complete === 0) return '';
  return isUnsure(all) ? 'Do limitu se vešel každý celý den, u\u00a0neúplných se to neví.' : 'Do limitu se vešel každý zapsaný den.';
}

/**
 * Sentences about the days that are over, the first one may be empty: `over`
 * about the limit of the fat, `stands` on how many days an average is.
 */
export function periodWords({ all, fat_limit: limit }) {
  const { days: count, complete, enough } = all;
  return {
    over: limit === null ? '' : overWords(all),
    stands: enough ? `Průměr stojí na ${complete} celých dnech ${outOf(count)}. Dny bez zápisu a\u00a0neúplné v\u00a0něm nejsou.`
      : fewWords(complete, count),
  };
}
