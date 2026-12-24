// Keeps a screen up to date: often while the model works on something, and on
// the return to the app or of the signal.

const OFTEN_MS = 1500;
const SELDOM_MS = 5000;
const OFFLINE_MS = 10_000;
/** Another phone may have changed something. */
const SETTLED_MS = 30_000;
/** After this long the model is slow, so there is no hurry. */
const HURRY_MS = 60_000;

/**
 * Returns a function that calls `load` now, one call at a time. `load`
 * resolves to `waiting` when something is being worked on, to `offline` when
 * the server did not answer, else to `settled`.
 */
export function refreshing(load, signal) {
  let timer = 0;
  let running = null;
  let again = false;
  let since = 0;

  const run = async () => {
    clearTimeout(timer);
    const state = await load();
    if (signal.aborted) return;
    since = state === 'waiting' ? since || Date.now() : 0;
    if (state === 'settled') timer = setTimeout(refresh, SETTLED_MS);
    if (state === 'offline') timer = setTimeout(refresh, OFFLINE_MS);
    if (state === 'waiting') timer = setTimeout(refresh, Date.now() - since < HURRY_MS ? OFTEN_MS : SELDOM_MS);
  };
  const refresh = () => {
    if (signal.aborted || document.hidden) return running;
    if (running) {
      again = true;
      return running;
    }
    running = run().finally(() => {
      running = null;
      if (again) {
        again = false;
        refresh();
      }
    });
    return running;
  };

  signal.addEventListener('abort', () => clearTimeout(timer));
  document.addEventListener('visibilitychange', refresh, { signal });
  addEventListener('online', refresh, { signal });
  return refresh;
}
