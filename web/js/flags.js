// What else than fat may matter to the diet, as chosen by the person.

import { fill, h } from './dom.js';
import { FLAGS, flagNames } from './verdict.js';
import { listed } from './format.js';

/** What was said about them, as the beginning of a sentence. */
export const flagWordsOf = (flags) => (flags.length > 0 ? `Je v\u00a0tom ${listed(flagNames(flags))}` : 'Nic smaženého, tučného ani ostrého');

/** Flags of food made of `parts`, as the server counts them: when nothing is known about one, never "none". */
export function flagsOfAll(parts) {
  const all = [...new Set(parts.flatMap((flags) => flags ?? []))];
  return all.length > 0 || (parts.length > 0 && parts.every(Boolean)) ? all : null;
}

/**
 * Buttons for the flags. `chosen` is a list, or null when nobody has said
 * anything yet, which is not the same as "nothing". `changed` is called after
 * each tap; with `settled` what was said once can be changed, but not left open
 * again.
 * Returns {element, read, isSaid, add, suggest}: `add` puts in the flags of a food
 * that was added; when nobody knows them (null), "nothing" said before it does not
 * hold any more. `suggest` those that follow from the food, as long as the
 * person has not tapped anything: that is what `isSaid` tells.
 */
export function flagsField(chosen, { changed = () => {}, settled = false } = {}) {
  let state = chosen && new Set(chosen);
  let isSaid = false;
  const element = h('div', { class: 'choices', role: 'group', 'aria-label': 'Co v tom je' });
  const button = (name, label, pressed, press) => h('button', {
    type: 'button', class: 'chip', 'aria-pressed': String(pressed), 'data-focus': `flag-${name}`, onclick: () => { isSaid = true; press(); draw(); changed(); },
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
    isSaid: () => isSaid,
    suggest: (flags) => {
      if (isSaid || String(flags) === String(state && [...state])) return;
      state = flags && new Set(flags);
      draw();
    },
    add: (flags) => {
      if (flags === null && state?.size === 0) state = null;
      else if (flags?.length > 0) state = new Set([...(state ?? []), ...flags]);
      else return;
      draw();
    },
  };
}

/**
 * {flags, flags_from} of what was read from a photo: what the person has said
 * comes first. That there are none holds only when no name of it, neither the
 * one on the photo nor the one known before, may say something else.
 */
export function flagsRead(read, about) {
  const { flags = null, flags_from: from = null, is_open: isOpen = Boolean(about) } = about ?? {};
  if (flags && from !== 'product') return { flags, flags_from: from };
  const evident = read.flags ?? flags;
  const isRuledOut = read.flags ? isOpen : evident?.length === 0 && read.is_open !== false;
  return evident && !isRuledOut ? { flags: evident, flags_from: 'product' } : { flags: null, flags_from: null };
}
