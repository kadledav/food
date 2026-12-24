// Ingredients whose values nobody knows. They are in no sum, so a meal with
// some of them must never look complete.

import { fill, h } from './dom.js';
import { listed, named, tied } from './format.js';

/** What is missing in the numbers next to it, null when nothing is. */
export const withoutWords = (names) => (names?.length > 0 ? `Nezapočítané: ${tied(listed(names))}.` : null);

/**
 * The list of them, with two ways out. `complete(name)` lets the person fill one
 * in and resolves to whether they did, `changed` is called after each change.
 * Returns {element, read}.
 */
export function unknownField(names, { complete, changed }) {
  let left = [...names];
  const element = h('div', {});
  const settle = (name) => {
    left = left.filter((one) => one !== name);
    draw();
    changed();
  };
  const draw = () => fill(element, left.length > 0 && h('section', { class: 'doubts' },
    h('h2', {}, left.length === 1 ? 'Jedna surovina nemá hodnoty' : 'Některé suroviny nemají hodnoty'),
    h('p', {}, left.length === 1 ? 'Součet je bez ní. Doplň ji, nebo ji vynech, když v\u00a0jídle není.' : 'Součet je bez nich. Doplň je, nebo je vynech, když v\u00a0jídle nejsou.'),
    h('ul', { class: 'unknowns' }, left.map((name) => h('li', {},
      h('strong', {}, name),
      h('span', { class: 'written-actions' },
        h('button', { type: 'button', class: 'link', 'aria-label': `Doplnit ${named(name)}`, onclick: async () => { if (await complete(name)) settle(name); } }, 'Doplnit'),
        h('button', { type: 'button', class: 'link', 'aria-label': `Vynechat ${named(name)}`, onclick: () => settle(name) }, 'Vynechat')))))));
  draw();
  return { element, read: () => [...left] };
}
