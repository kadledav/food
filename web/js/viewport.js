// The keyboard of a phone covers the page without making it smaller. The
// visible part is told to the styles, and the button of the form being filled
// in is kept above the keyboard.

const view = globalThis.visualViewport;
const GAP = 12;
/** Less than this is only a bar of the browser. */
const KEYBOARD = 100;

function measure() {
  const root = document.documentElement;
  const keyboard = Math.max(0, root.clientHeight - view.height);
  root.style.setProperty('--visible-top', `${view.offsetTop}px`);
  root.style.setProperty('--visible-height', `${view.height}px`);
  root.style.setProperty('--keyboard', `${keyboard}px`);
  // A bar with the button of what is being filled in stands on the keyboard.
  const covered = view.scale === 1 && keyboard > KEYBOARD ? Math.max(0, keyboard - view.offsetTop) : 0;
  root.style.setProperty('--lift', `${covered}px`);
  root.classList.toggle('typing', covered > 0);
  // While the person zooms in, everything stays under their fingers.
  if (view.scale === 1 && keyboard > KEYBOARD) {
    showButton();
    showField();
  }
}

/** The field being filled in, null outside a page: a dialog looks after itself. */
function typedInto() {
  const field = document.activeElement;
  return field?.matches('input, textarea, select') && !field.closest('dialog') ? field : null;
}

/** Scrolls by what is hidden, but never so far that the field itself leaves at the top. */
function reveal(field, hidden) {
  const room = field.getBoundingClientRect().top - view.offsetTop - 2 * GAP;
  if (hidden > 0 && room > 0) scrollBy({ top: Math.min(hidden, room), behavior: 'instant' });
}

function showButton() {
  const field = typedInto();
  const button = field?.form?.querySelector('[type="submit"]');
  if (button) reveal(field, button.getBoundingClientRect().bottom + GAP - view.offsetTop - view.height);
}

/** So much of what the keyboard leaves is kept for what a screen may say there, see standing.js. */
const TOLD = 0.4;

/**
 * The field must not end behind the bar that stands on the keyboard. What the screen says comes
 * later than the keyboard, so its room is made beforehand: then nothing moves when it comes.
 */
function showField() {
  const field = typedInto();
  const bar = document.querySelector('.product-bar, .form-bar, .bar:has(> .standing)');
  if (!field || !bar) return;
  const told = bar.querySelector(':scope > .standing') ? view.offsetTop + view.height * (1 - TOLD) : Infinity;
  reveal(field, field.getBoundingClientRect().bottom + GAP - Math.min(told, bar.getBoundingClientRect().top));
}

/** Safari may leave fixed bars shifted once the keyboard is gone; any scrolling puts them back. */
function settle() {
  if (view.scale !== 1 || view.offsetTop <= 0 || view.height < innerHeight - 1) return;
  scrollBy(0, -1);
  scrollBy(0, 1);
}

/** With large text a bar would hide too much; then it keeps only the needful. */
const MOST_COVERED = 0.36;

/**
 * How much of the page the bar at the bottom covers, so that the end of the
 * page can be scrolled above it whatever its content and the size of the text.
 */
function tellBar(bar) {
  // Measured with everything in it, also with what only comes and goes: nothing under the finger changes its size with that.
  const away = [...bar?.querySelectorAll('[data-comes][hidden]') ?? []];
  for (const one of away) one.hidden = false;
  bar?.classList.remove('tight');
  bar?.classList.toggle('tight', bar.offsetHeight > innerHeight * MOST_COVERED);
  // The page keeps the room for it all the time: a shorter one would jump when it is scrolled to its end.
  document.documentElement.style.setProperty('--bar', `${bar?.offsetHeight ?? 0}px`);
  for (const one of away) one.hidden = true;
}
/** In the next frame: a bar that changes while it is being measured is an error of the page. */
const covering = new ResizeObserver(([{ target }]) => requestAnimationFrame(() => {
  if (!target.isConnected) return;
  tellBar(target);
  if (document.documentElement.classList.contains('typing')) showField();
}));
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
