// Says that the app did not start. A classic script of its own: when one module
// does not come, none of them runs, and the page would stay blank without a word.

(() => {
  /**
   * For so many seconds nothing has come and nothing is drawn. Over the slowest
   * networks a file came after 20 s at most, and a running app waits for its
   * data as long before it speaks for itself.
   */
  const SILENCE_S = 25;
  const PATIENCE_MS = 10_000;

  const screen = document.getElementById('screen');

  /** Would anything come instead of this page? A login of a proxy would too, but not an error of the browser. */
  async function canLoad() {
    const ending = new AbortController();
    const limit = setTimeout(() => ending.abort(), PATIENCE_MS);
    try {
      return (await fetch(location.pathname, { cache: 'no-store', redirect: 'manual', signal: ending.signal })).status < 500;
    } catch {
      return false;
    } finally {
      clearTimeout(limit);
    }
  }

  async function tryAgain({ currentTarget: button }) {
    if (button.ariaBusy === 'true') return;
    button.ariaBusy = 'true';
    // The app may have started meanwhile, and then it has drawn over the button.
    if (await canLoad() && button.isConnected) location.reload();
    else button.ariaBusy = 'false';
  }

  let silent = 0;
  new PerformanceObserver(() => { silent = 0; }).observe({ type: 'resource', buffered: true });
  // Only seconds in which the page runs: a phone put away meanwhile does not count.
  const watch = setInterval(() => {
    silent += 1;
    if (!screen.hasChildNodes() && silent < SILENCE_S) return;
    clearInterval(watch);
    if (screen.hasChildNodes()) return;
    screen.append(document.getElementById('not-started').content.cloneNode(true));
    screen.querySelector('button').onclick = tryAgain;
    screen.focus({ preventScroll: true });
  }, 1000);
})();
