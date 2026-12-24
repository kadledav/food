// The way to Google and back. Google returns the browser to an address of its
// own; what it brings is taken out of there before anything else happens, so
// that it stays neither on the screen nor in the history.

import * as api from './api.js';
import { h } from './dom.js';
import { form } from './form.js';
import { fullDay, momentOf } from './format.js';

const RETURN = '/google';
/** Until the browser leaves the page. When it does not, the button works again. */
const LEAVING_MS = 10_000;
/** In the storage of this window: the screen to come back to. */
const BACK = 'food.back';
/** A proof by Google that ends so soon is not worth beginning with. */
const ENOUGH_MS = 30_000;

/** "eva@example.com, od 24. 12. 2026", so that an account that somebody else has added is noticed. */
export const linkWords = ({ email, since }) => `${email}, od\u00a0${fullDay(momentOf(since * 1000).date).replaceAll(' ', '\u00a0')}`;

/** What Google has sent the browser back with, {state, code, error}, or null; to be asked once, before the first screen. */
export function broughtBack() {
  if (location.pathname !== RETURN) return null;
  const query = new URLSearchParams(location.search);
  history.replaceState(null, '', '/#/');
  return { state: query.get('state'), code: query.get('code'), error: query.get('error') };
}

/**
 * Lets the server finish what the browser went to Google for. Returns
 * {done, problem}: `done` is "login", "link" or "proof", null when nothing
 * happened, and then `problem` is why, or null when the person gave it up.
 */
export async function finish({ state, code }) {
  if (!state || !code) return { done: null, problem: null };
  try {
    const answer = await api.finishGoogle(state, code);
    return { done: answer?.done ?? 'login', problem: null };
  } catch (problem) {
    if (!(problem instanceof api.ApiError)) throw problem;
    return { done: null, problem };
  }
}

/** The address of the screen that the browser left for Google, or null; to be asked once. */
export function leftScreen() {
  try {
    const hash = sessionStorage.getItem(BACK);
    sessionStorage.removeItem(BACK);
    return hash && `/${hash}`;
  } catch {
    return null;
  }
}

/** Without a storage the person only has to find the screen again. */
function keepScreen(hash) {
  try {
    if (hash) sessionStorage.setItem(BACK, hash);
    else sessionStorage.removeItem(BACK);
  } catch { /* as said above */ }
}

/**
 * Sends the browser where `begin` says; `begin` is a call of the API that
 * answers {address}. With `isBack` it is to come back to this very screen.
 */
export async function depart(begin, { isBack = false } = {}) {
  const { address } = await begin();
  keepScreen(isBack ? location.hash : null);
  location.assign(address);
  await new Promise((resolve) => {
    setTimeout(resolve, LEAVING_MS);
    // The way back of the browser may show this very page again.
    addEventListener('pageshow', resolve, { once: true });
  });
}

/**
 * The proof of who it is where people log in only by Google. It holds for so
 * many more `seconds`, by the clock of this phone.
 */
export function googleProof(seconds) {
  let until = Date.now() + seconds * 1000;
  return {
    holds: () => until - Date.now() > ENOUGH_MS,
    /** The server says that it does not hold any more. */
    end: () => { until = 0; },
  };
}

/** The button for that proof. The page is lost by it, so before anything is written; the person comes back to this screen. */
export const proveForm = (...words) => form({ button: 'Potvrdit přes Google', busy: 'Otevírám Google…', onsubmit: () => depart(api.proveByGoogle, { isBack: true }) },
  h('p', {}, 'Vrátíš se sem a\u00a0na všechno tady budeš mít 5\u00a0minut.'),
  words);
