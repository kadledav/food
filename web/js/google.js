// The way to Google and back. Google returns the browser to an address of its
// own; what it brings is taken out of there before anything else happens, so
// that it stays neither on the screen nor in the history.

import * as api from './api.js';
import { fullDay, momentOf } from './format.js';

const RETURN = '/google';
/** Until the browser leaves the page. When it does not, the button works again. */
const LEAVING_MS = 10_000;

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

/** Sends the browser where `begin` says; `begin` is a call of the API that answers {address}. */
export async function depart(begin) {
  const { address } = await begin();
  location.assign(address);
  await new Promise((resolve) => {
    setTimeout(resolve, LEAVING_MS);
    // The way back of the browser may show this very page again.
    addEventListener('pageshow', resolve, { once: true });
  });
}
