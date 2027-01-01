// Says that the app did not start. A classic script of its own: when one module
// does not come, none of them runs, and the page would stay blank without a word.
// Once they run, the app speaks for itself, see main.js.

(() => {
  /**
   * For so many seconds nothing may come before it is said. The silence is
   * counted, not the start: over a slow network that takes a minute, but
   * something comes all the time. The worker tells of every piece. Without it
   * only whole files are seen, and at 15 kB/s none came for 5.7 s.
   */
  const SILENCE_S = navigator.serviceWorker?.controller ? 6 : 10;
  /** For how long "Zkusit znovu" waits for the page and for the worker. */
  const PATIENCE_MS = 4000;

  const screen = document.getElementById('screen');
  let styles = document.querySelector('link[rel="stylesheet"]');
  let message = null;

  /** The app says that it runs. Modules of a version that did not say it yet are known by what they draw. */
  const isRunning = () => 'runs' in document.documentElement.dataset || [...screen.children].some((child) => child !== message);

  /** Would the page come? Else the browser would show its own error instead of the message. */
  async function canLoad() {
    const ending = new AbortController();
    const limit = setTimeout(() => ending.abort(), PATIENCE_MS);
    try {
      return (await fetch(location.pathname, { signal: ending.signal })).ok;
    } catch {
      return false;
    } finally {
      clearTimeout(limit);
    }
  }

  /** The worker looks for what is wrong with its files, else the same would come again. */
  const mend = () => new Promise((resolve) => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = resolve;
    setTimeout(resolve, PATIENCE_MS);
    if (navigator.serviceWorker?.controller) navigator.serviceWorker.controller.postMessage({ mendUntil: Date.now() + PATIENCE_MS }, [port2]);
    else resolve();
  });

  async function tryAgain({ currentTarget: button }) {
    if (button.ariaBusy) return;
    button.ariaBusy = 'true';
    if (await canLoad()) {
      await mend();
      location.reload();
    }
    button.ariaBusy = null;
  }

  const make = (name, properties, ...inside) => {
    const made = Object.assign(document.createElement(name), properties);
    made.append(...inside);
    return made;
  };

  /** The same words and look as when the running app does not reach the server, see failed() in main.js. */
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
  const heard = () => { silent = 0; };
  const coming = new PerformanceObserver(heard);
  coming.observe({ type: 'resource', buffered: true });
  navigator.serviceWorker?.addEventListener('message', heard);
  // Only seconds in which the page runs: a phone put away meanwhile does not count.
  const watch = setInterval(() => {
    const runs = isRunning();
    if (runs) message?.remove();
    if (runs && (styles === null || styles.sheet)) {
      clearInterval(watch);
      coming.disconnect();
      navigator.serviceWorker?.removeEventListener('message', heard);
      return;
    }
    silent += 1;
    if (silent < SILENCE_S) return;
    if (styles && !styles.sheet) askForStyles();
    if (!runs && !message) tell();
  }, 1000);
})();
