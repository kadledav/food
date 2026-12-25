// What a screen says about all that it shows, above all that there is no
// signal. It comes and goes by itself, so it stands in the bar at the bottom:
// in the page it would move everything under the finger.

import { fill, h } from './dom.js';
import { status } from './parts.js';

/** Returns {element, say}: `element` belongs into the bar of the screen, `say` takes the words and the kind of `status`, or null. */
export function standing() {
  const element = h('div', { class: 'standing', role: 'status' });
  let said = null;
  return {
    element,
    say: (words, kind = 'missing') => {
      const text = words || null;
      if (text === said) return;
      said = text;
      fill(element, text && status(kind, text));
    },
  };
}
