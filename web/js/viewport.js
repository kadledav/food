// The keyboard of a phone covers the page without making it smaller. The
// visible part is told to the styles, and the button of the form being filled
// in is kept above the keyboard.

const view = globalThis.visualViewport;
const GAP = 12;

function measure() {
  const root = document.documentElement;
  const keyboard = Math.max(0, root.clientHeight - view.height);
  root.style.setProperty('--visible-top', `${view.offsetTop}px`);
  root.style.setProperty('--visible-height', `${view.height}px`);
  root.style.setProperty('--keyboard', `${keyboard}px`);
  // While the person zooms in, everything stays under their fingers.
  if (view.scale === 1 && keyboard > 100) showButton();
}

function showButton() {
  const field = document.activeElement;
  const button = field?.matches('input, textarea, select') && field.form?.querySelector('[type="submit"]');
  if (!button || field.closest('dialog')) return;
  const end = view.offsetTop + view.height;
  const hidden = button.getBoundingClientRect().bottom + GAP - end;
  const room = field.getBoundingClientRect().top - view.offsetTop - 2 * GAP;
  if (hidden > 0 && room > 0) scrollBy({ top: Math.min(hidden, room), behavior: 'instant' });
}

/** Safari may leave fixed bars shifted once the keyboard is gone; any scrolling puts them back. */
function settle() {
  if (view.scale !== 1 || view.offsetTop <= 0 || view.height < innerHeight - 1) return;
  scrollBy(0, -1);
  scrollBy(0, 1);
}

/**
 * How much of the page the bar at the bottom covers, so that the end of the
 * page can be scrolled above it whatever its content and the size of the text.
 */
/** With large text a bar would hide too much; then it keeps only the needful. */
const MOST_COVERED = 0.36;
function tellBar(bar) {
  // Measured with everything in it, so that it does not flicker between the two.
  bar?.classList.remove('tight');
  bar?.classList.toggle('tight', bar.offsetHeight > innerHeight * MOST_COVERED);
  document.documentElement.style.setProperty('--bar', `${bar?.offsetHeight ?? 0}px`);
}
/** In the next frame: a bar that changes while it is being measured is an error of the page. */
const covering = new ResizeObserver(([{ target }]) => requestAnimationFrame(() => { if (target.isConnected) tellBar(target); }));
/** `bar` is the one of the shown screen, null without any. */
export function watchBar(bar) {
  covering.disconnect();
  if (bar) covering.observe(bar);
  // The observer comes only after the page was scrolled to its place.
  tellBar(bar);
}

if (view) {
  view.addEventListener('resize', settle);
  view.addEventListener('resize', measure);
  view.addEventListener('scroll', measure);
  document.addEventListener('focusin', () => setTimeout(measure, 300));
  measure();
}
