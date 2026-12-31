// Says that the app did not start. A classic script of its own: when one module
// does not come, none of them runs, and the page would stay blank without a word.

(() => {
  /**
   * For so many seconds nothing may come before it is said. A first visit over
   * a slow network takes a minute, but something comes all the time: the
   * longest silence measured was under 3 s. So the silence is counted, not the start.
   */
  const SILENCE_S = 6;
  /** For how long "Zkusit znovu" waits to hear whether there is a signal. */
  const SIGNAL_MS = 5000;
  /** Written by "Zkusit znovu" until the app starts. */
  const RETRIED = 'start-retried';

  const screen = document.getElementById('screen');
  let styles = document.querySelector('link[rel="stylesheet"]');
  let message = null;

  const isStarted = () => [...screen.children].some((child) => child !== message);

  function markRetried(isRetried) {
    try {
      if (isRetried) sessionStorage.setItem(RETRIED, 'yes');
      else sessionStorage.removeItem(RETRIED);
    } catch { /* Then every time is the first one. */ }
  }

  function wasRetried() {
    try {
      return sessionStorage.getItem(RETRIED) !== null;
    } catch {
      return false;
    }
  }

  /** The worker does not answer for its own file, so this really asks the server. */
  async function hasSignal() {
    const ending = new AbortController();
    const limit = setTimeout(() => ending.abort(), SIGNAL_MS);
    try {
      return (await fetch('/sw.js', { method: 'HEAD', cache: 'no-store', signal: ending.signal })).ok;
    } catch {
      return false;
    } finally {
      clearTimeout(limit);
    }
  }

  /**
   * The next page comes without the worker. The started app registers it again,
   * and it downloads all its files anew.
   */
  async function dropWorker() {
    const workers = await navigator.serviceWorker?.getRegistrations() ?? [];
    await Promise.all(workers.map((worker) => worker.unregister()));
  }

  /**
   * When loading again has not helped once, what the worker gives is wrong.
   * Without a signal it stays: then there is nothing else to start from.
   */
  async function tryAgain({ currentTarget: button }) {
    button.disabled = true;
    button.setAttribute('aria-busy', 'true');
    if (wasRetried() && await hasSignal()) await dropWorker().catch(() => {});
    markRetried(true);
    location.reload();
  }

  const make = (name, properties, ...inside) => {
    const made = Object.assign(document.createElement(name), properties);
    made.append(...inside);
    return made;
  };

  /**
   * The same words and look as when the started app does not reach the server,
   * see failed() in main.js. The first screen of the app takes its place.
   */
  function tell() {
    message = make('section', { className: 'account' },
      make('h1', {}, 'Nejde to načíst'),
      make('p', {}, 'Server neodpovídá. Zkontroluj připojení.'),
      make('button', { type: 'button', className: 'primary', onclick: tryAgain }, 'Zkusit znovu'));
    screen.replaceChildren(message);
    screen.focus({ preventScroll: true });
  }

  /**
   * Until the styles come, the browser paints nothing at all. These are asked
   * for once more, and the page is painted without them meanwhile. The other
   * address keeps them from waiting for the first answer.
   */
  function askForStyles() {
    const again = make('link', { rel: 'stylesheet', media: 'print', href: `${styles.href}?again` });
    again.onload = () => { again.media = 'all'; };
    styles.replaceWith(again);
    styles = null;
  }

  let silent = 0;
  const coming = new PerformanceObserver(() => { silent = 0; });
  coming.observe({ type: 'resource', buffered: true });
  // Only seconds in which the page runs: a phone put away meanwhile does not count.
  const watch = setInterval(() => {
    if (isStarted() && (styles === null || styles.sheet)) {
      clearInterval(watch);
      coming.disconnect();
      markRetried(false);
      return;
    }
    silent += 1;
    if (silent < SILENCE_S) return;
    if (styles && !styles.sheet) askForStyles();
    if (!isStarted() && !message) tell();
  }, 1000);
})();
