// Changes the page for a new version of the app. The service worker has it
// ready soon after the opening. The page then loads again by itself only while
// nobody has done anything with it yet. Later there is a line with "Načíst":
// a phone hides the page also during the camera, so being hidden or shown says
// nothing about whether it is used.

import { atRest, isEmpty } from './queue.js';

/** So soon after the opening nobody minds that the screen blinks. */
const OPENING_MS = 8000;
/** The return after such a time is an opening too. */
const AWAY_MS = 30 * 60_000;
/** Not again by itself for this long, whatever the server sends. */
const ONCE_MS = 600_000;
const LOADED_AT = 'version-loaded';

/** What would be lost, or is just being done; the last one is an open camera or gallery. */
const BUSY = 'dialog[open], [aria-busy="true"], .just-written > *, input:focus, textarea:focus, select:focus, input[type="file"]';

let ready = false;
/** Until when the page may load by itself, 0 since somebody touched it. */
let untouchedUntil = Date.now() + OPENING_MS;
let hiddenAt = 0;
/** Was a camera or a gallery opened since the page was last shown? */
let picked = false;
let guarded = () => false;

/** Is there a new version that waits for "Načíst"? */
export const isWaiting = () => ready;

const isWritten = (field) => field.value !== field.defaultValue || field.checked !== field.defaultChecked;
const canGo = () => atRest() && !guarded() && !document.querySelector(BUSY)
  && ![...document.querySelectorAll('input, textarea')].some(isWritten);

/** Loads the new version when nothing is lost by it; false when it would be. */
export function loadNew() {
  if (!canGo()) return false;
  location.reload();
  return true;
}

/** The mark comes first: without it the page could go round in a circle. */
function isFirst() {
  try {
    if (Date.now() - Number(sessionStorage.getItem(LOADED_AT)) < ONCE_MS) return false;
    sessionStorage.setItem(LOADED_AT, String(Date.now()));
    return true;
  } catch {
    return false;
  }
}

/** Loads the new version by itself, or offers it. */
function change() {
  if (Date.now() < untouchedUntil && !document.hidden && canGo() && isFirst()) location.reload();
  else document.dispatchEvent(new Event('newversion'));
}

function shown() {
  const away = hiddenAt > 0 && Date.now() - hiddenAt >= AWAY_MS;
  if (away && !picked && isEmpty() && canGo()) {
    untouchedUntil = Date.now() + OPENING_MS;
    if (ready) change();
  }
  picked = false;
  navigator.serviceWorker.getRegistration().then((found) => found?.update()).catch(() => {});
}

/** `isGuarded` tells whether the shown screen may have something unsaved. */
export async function watchVersions(isGuarded) {
  if (!('serviceWorker' in navigator)) return;
  guarded = isGuarded;
  const touched = ({ target }) => {
    untouchedUntil = 0;
    if (target instanceof HTMLInputElement && target.type === 'file') picked = true;
  };
  for (const type of ['pointerdown', 'keydown', 'input', 'click']) addEventListener(type, touched, { capture: true, passive: true });
  let isFirstWorker = navigator.serviceWorker.controller === null;
  navigator.serviceWorker.addEventListener('controllerchange', () => {
    // The first worker of all brings nothing new.
    if (!isFirstWorker) {
      ready = true;
      change();
    }
    isFirstWorker = false;
  });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) {
      shown();
      return;
    }
    hiddenAt = Date.now();
    untouchedUntil = 0;
  });
  await navigator.serviceWorker.register('/sw.js').catch(() => {});
}
