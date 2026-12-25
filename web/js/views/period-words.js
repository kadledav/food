// What a week, a month and a quarter of "Přehled" say about their days. One
// rule for all of them: an average is only of whole days, next to it is on how
// many it stands, and of a day with a hole nobody says that it was a good one.
// The numbers are the server's.

import { grams, kcal, number, outOf, plural } from '../format.js';

const days = (count) => plural(count, 'den', 'dny', 'dní');
/** So many whole days are not `enough` for the server. */
const FEW = ['Zapsaný celý není žádný den', 'Zapsaný celý je jen 1\u00a0den', 'Zapsané celé jsou jen 2\u00a0dny'];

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

function overWords({ written, complete, over }) {
  // Of a day with something missing nobody knows whether it was within the limit.
  const isUnsure = written > complete;
  if (over > 0) return `Přes limit ${over === 1 ? 'byl' : over < 5 ? 'byly' : 'bylo'} ${isUnsure ? 'nejméně ' : ''}${days(over)} ${outOf(written)} zapsaných.`;
  if (complete === 0) return '';
  return isUnsure ? 'Do limitu se vešel každý celý den, u\u00a0neúplných se to neví.' : 'Do limitu se vešel každý zapsaný den.';
}

/**
 * Sentences about the days that are over, some of them empty: `average` of the
 * fat, `over` about its limit, `stands` on what the average is, `energy`.
 */
export function periodWords({ all, fat_limit: limit, target }) {
  const { days: count, complete, enough, average } = all;
  const aim = fatAim({ fat_limit: limit, target });
  return {
    average: enough ? `Průměr celých dní je ${grams(fatOf(average, limit), aim?.value)} na den${aim ? `, ${aim.text}` : ''}.` : '',
    over: limit === null ? '' : overWords(all),
    stands: enough ? `Průměr stojí na ${complete} celých dnech ${outOf(count)}. Dny bez zápisu a\u00a0neúplné v\u00a0něm nejsou.`
      : `${FEW[complete]} ${outOf(count)}, průměr by nic neřekl.`,
    energy: enough ? `Průměr ${complete} celých dní je ${kcal(average.kcal)} na den${target ? `, cíl ${kcal(target.kcal)}` : ''}.` : '',
  };
}
