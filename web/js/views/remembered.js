// "Minule": better values for an item than the estimate has, from an earlier
// correction or an own food. Only offered, never used by itself.

import { h } from '../dom.js';
import { kcal, named } from '../format.js';
import { fatRange } from '../parts.js';

/** What is different, as it would be read; when it is neither fat nor energy, the energy says enough. */
function difference(item, better, limits) {
  const fat = `${fatRange(better, limits)} tuku`;
  const energy = kcal(better.kcal);
  return [
    fatRange(item, limits) !== fatRange(better, limits) && fat,
    kcal(item.kcal) !== energy && energy,
  ].filter(Boolean).join(', ') || `${fat}, ${energy}`;
}

/** The offer under the item at `position`, null when there is none. `settle(apply)` answers it. */
export function remembered({ items, proposals }, position, limits, settle) {
  const offer = (proposals ?? []).find((one) => one.position === position);
  if (!offer) return null;
  const whose = offer.source === 'food' ? `Tvoje potravina ${named(offer.item.name)}` : 'Minule';
  return h('div', { class: 'remembered' },
    h('p', {}, `${whose}: ${difference(items[position], offer.item, limits)}`),
    h('span', { class: 'written-actions' },
      h('button', { type: 'button', class: 'link', 'data-focus': `use-${position}`, onclick: () => settle(true) }, 'Použít'),
      h('button', { type: 'button', class: 'link', 'data-focus': `leave-${position}`, onclick: () => settle(false) }, 'Nechat')));
}
