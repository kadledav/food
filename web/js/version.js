// Changes the page for a new version of the app. The service worker has it
// ready soon after the opening; the page then loads again by itself, but never
// when something could be lost by it or when somebody is just using it.

import { atRest } from './queue.js';

/** So soon after the opening nobody minds that the screen blinks. */
const OPENING_MS = 8000;
/** Not again by itself for this long, whatever the server sends. */
const ONCE_MS = 600_000;
const LOADED_AT = 'version-loaded';

/** What would be lost, or is just being done. */
const BUSY = 'dialog[open], [aria-busy="true"], .just-written > *, input:focus, textarea:focus, select:focus';

let ready = false;
let touched = false;
let opened = performance.now();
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

function arrived() {
  ready = true;
  if (!touched && performance.now() - opened < OPENING_MS && canGo() && isFirst()) location.reload();
  else document.dispatchEvent(new Event('newversion'));
}

/** `isGuarded` tells whether the shown screen may have something unsaved. */
export async function watchVersions(isGuarded) {
  if (!('serviceWorker' in navigator)) return;
  guarded = isGuarded;
  for (const type of ['pointerdown', 'keydown', 'input']) addEventListener(type, () => { touched = true; }, { capture: true, passive: true });
  // The first worker of all brings nothing new.
  if (navigator.serviceWorker.controller !== null) navigator.serviceWorker.addEventListener('controllerchange', arrived);
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      if (ready) loadNew();
      return;
    }
    // The return to the app is an opening too.
    opened = performance.now();
    touched = false;
    navigator.serviceWorker.getRegistration().then((found) => found?.update()).catch(() => {});
  });
  await navigator.serviceWorker.register('/sw.js').catch(() => {});
}
