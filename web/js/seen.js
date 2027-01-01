// A tap is about what was drawn under it. What a screen knows may be newer: its
// drawing waits for the finger (touch.js), and so may the tap itself for an
// answer or for a sheet. So it never acts on the newest state only by a position
// in it, it asks first whether that is still the same thing.

import { ApiError } from './api.js';

/**
 * `look()` returns what the screen is about now, `words` say that it is another one.
 * Returns {draw, tapped}. `draw()` is called whenever it is drawn. `tapped(isSame)` belongs to the beginning of what a
 * tap does: it throws unless `isSame(drawn, present)`, and returns the same check, to be called again after a wait.
 */
export function seen(look, words) {
  let drawn = look();
  return {
    draw: () => { drawn = look(); },
    tapped: (isSame) => {
      const under = drawn;
      const check = () => { if (!isSame(under, look())) throw new ApiError(words, 409); };
      check();
      return check;
    },
  };
}
