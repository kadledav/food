// What else than fat may matter to the diet, as chosen by the person.

import { fill, h } from './dom.js';
import { FLAGS, flagNames } from './verdict.js';
import { listed } from './format.js';

/** What was said about them, as the beginning of a sentence. */
export const flagWordsOf = (flags) => (flags.length > 0 ? `Je v\u00a0tom ${listed(flagNames(flags))}` : 'Nic smaženého, tučného ani ostrého');

/**
 * Buttons for the flags. `chosen` is a list, or null when nobody has said
 * anything yet, which is not the same as "nothing". `changed` is called after
 * each tap; with `settled` what was said once can be changed, but not left open
 * again.
 * Returns {element, read, add}: `add` puts in the flags of a food that was added.
 */
export function flagsField(chosen, { changed = () => {}, settled = false } = {}) {
  let state = chosen && new Set(chosen);
  const element = h('div', { class: 'choices', role: 'group', 'aria-label': 'Co v tom je' });
  const button = (name, label, pressed, press) => h('button', {
    type: 'button', class: 'chip', 'aria-pressed': String(pressed), 'data-focus': `flag-${name}`, onclick: () => { press(); draw(); changed(); },
  }, label);
  const none = () => button('none', 'nic z toho', state?.size === 0, () => { state = state?.size === 0 && !(settled && chosen) ? null : new Set(); });
  const draw = () => fill(element,
    none(),
    Object.entries(FLAGS).map(([name, label]) => button(name, label, state?.has(name) ?? false, () => {
      state = new Set(state ?? []);
      if (!state.delete(name)) state.add(name);
    })));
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
