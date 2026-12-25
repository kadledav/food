// What stands at a verdict when the server does not know all that was eaten.

import { dayAddress } from '../address.js';
import { h, icon } from '../dom.js';
import { uncountedWords } from '../holding.js';

const line = (...said) => h('p', { class: 'verdict missing uncounted' }, icon('missing'), h('span', {}, said));

/** The same on the diary itself, which is where the way leads; `words` as from `uncountedWords`. */
export const uncountedHere = ({ what }) => line(what);

/** The sentence with the way to the row where it is put right, false when nothing of the day `date` is missing. `own` as in `holds`. */
export function uncounted(date, own = null) {
  const words = uncountedWords(date, own);
  return words !== null && line(`${words.what} `, h('a', { href: dayAddress(date) }, words.way));
}
