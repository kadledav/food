// What stands at a verdict when the server does not know all that was eaten.

import { dayAddress } from '../address.js';
import { h, icon } from '../dom.js';
import { uncountedWords } from '../holding.js';

/** The sentence with the way to the row where it is put right, false when nothing of the day `date` is missing. `own` as in `holds`. */
export function uncounted(date, own = null) {
  const words = uncountedWords(date, own);
  return words !== null && h('p', { class: 'verdict missing uncounted' }, icon('missing'),
    h('span', {}, `${words.what} `, h('a', { href: dayAddress(date) }, words.way)));
}
