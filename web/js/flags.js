// What else than fat may matter to the diet, as chosen by the person.

import { fill, h } from './dom.js';
import { FLAGS } from './verdict.js';

/**
 * Buttons for the flags. `chosen` is a list, or null when nobody has said
 * anything yet, which is not the same as "nothing". Returns {element, read,
 * add}: `add` puts in the flags of a food that was added.
 */
export function flagsField(chosen) {
  let state = chosen && new Set(chosen);
  const element = h('div', { class: 'choices', role: 'group', 'aria-label': 'Co v tom je' });
  const button = (name, label, pressed, press) => h('button', {
    type: 'button', class: 'chip', 'aria-pressed': String(pressed), 'data-focus': `flag-${name}`, onclick: () => { press(); draw(); },
  }, label);
  const draw = () => fill(element,
    Object.entries(FLAGS).map(([name, label]) => button(name, label, state?.has(name) ?? false, () => {
      state = new Set(state ?? []);
      if (!state.delete(name)) state.add(name);
    })),
    button('none', 'nic z toho', state?.size === 0, () => { state = state?.size === 0 ? null : new Set(); }));
  draw();
  return {
    element,
    read: () => state && [...state],
    add: (flags) => {
      if (!flags?.length) return;
      state = new Set([...(state ?? []), ...flags]);
      draw();
    },
  };
}
