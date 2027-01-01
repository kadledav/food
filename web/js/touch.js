// The finger on the screen. What is drawn anew under it loses the tap, or gives
// it to what has come to that place, so an answer waits until the finger is gone.

/** The click comes only after the finger is lifted, on a phone a moment later. */
const CLICK_MS = 350;
/** Nobody holds a button that long; a browser may forget to say that the finger is gone. */
const LONGEST_MS = 3000;

/** {turn, over, end, until, timer, hasLanded} while a finger is down or its click may still come; `hasLanded` once the click is here. */
let press = null;
/** The fingers that are down. */
const down = new Set();
/** How many times a finger came down. */
let turn = 0;

function end() {
  if (!press) return;
  clearTimeout(press.timer);
  press.end();
  press = null;
  // The browser may have forgotten about some of them.
  down.clear();
}
function endIn(ms) {
  clearTimeout(press.timer);
  press.timer = setTimeout(end, Math.min(ms, press.until - Date.now()));
}

addEventListener('pointerdown', ({ pointerId }) => {
  if (!press) {
    let over;
    press = { over: new Promise((resolve) => { over = resolve; }), until: Date.now() + LONGEST_MS, timer: 0 };
    press.end = over;
  }
  turn += 1;
  down.add(pointerId);
  Object.assign(press, { turn, hasLanded: false });
  endIn(LONGEST_MS);
}, true);
/** The last one decides: another finger may still hold something. */
const lifted = (then) => ({ pointerId }) => {
  down.delete(pointerId);
  if (press && down.size === 0) then();
};
addEventListener('pointerup', lifted(() => endIn(CLICK_MS)), true);
// It moves the page, so there will be no click.
addEventListener('pointercancel', lifted(end), true);
// First what was tapped does its work.
addEventListener('click', () => {
  if (!press || down.size > 0) return;
  press.hasLanded = true;
  endIn(0);
}, true);

/** Resolves as soon as no tap is under way: at once, or when it is done. */
export const untouched = () => press?.over ?? Promise.resolve();

/**
 * `draw` of something that is drawn also by itself, not only by what the person does. While a tap is under way it
 * waits, and then draws once, however many times it was wanted. What the tap itself does is drawn at once, and so is
 * what was made only after the finger came down: it is not under it. `signal` ends with the screen.
 * Only the drawing waits, never what the screen knows: a handler that means one of more things, by its place or as the
 * last one, keeps the one that was drawn and finds out where it is now.
 */
export function steady(draw, signal) {
  const made = turn;
  let isWaiting = false;
  const drawNow = () => {
    isWaiting = false;
    draw();
  };
  return () => {
    if (!press || press.hasLanded || press.turn === made) drawNow();
    else if (!isWaiting) {
      isWaiting = true;
      press.over.then(() => { if (isWaiting && !signal.aborted) drawNow(); });
    }
  };
}
