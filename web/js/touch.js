// The finger on the screen. What is drawn anew under it loses the tap, or gives
// it to what has come to that place, so an answer waits until the finger is gone.

/** The click comes only after the finger is lifted, on a phone a moment later. */
const CLICK_MS = 350;
/** Nobody holds a button that long; a browser may forget to say that the finger is gone. */
const LONGEST_MS = 3000;

/** {over, end, timer} while a finger is down or its click may still come. */
let press = null;

function end() {
  if (!press) return;
  clearTimeout(press.timer);
  press.end();
  press = null;
}
function endIn(ms) {
  clearTimeout(press.timer);
  press.timer = setTimeout(end, ms);
}

addEventListener('pointerdown', () => {
  if (!press) {
    let over;
    press = { over: new Promise((resolve) => { over = resolve; }), timer: 0 };
    press.end = over;
  }
  endIn(LONGEST_MS);
}, true);
addEventListener('pointerup', () => { if (press) endIn(CLICK_MS); }, true);
// It moves the page, so there will be no click.
addEventListener('pointercancel', end, true);
// First what was tapped does its work.
addEventListener('click', () => { if (press) endIn(0); }, true);

/** Resolves as soon as no tap is under way: at once, or when it is done. */
export const untouched = () => press?.over ?? Promise.resolve();
