// Keeps the pages of the app in the phone, so that it opens at once and also
// without a signal. Data never go through here, only the files of the app. The
// server fills in both constants; a new version replaces all files together.

const VERSION = '{{version}}';
const FILES = ['{{files}}'];
/** As long as the page waits for data, see api.js. */
const PATIENCE_MS = 20_000;

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    // Left by a worker that was dropped, see start-watch.js: written over it, all
    // the files are gone in WebKit.
    await caches.delete(VERSION);
    const cache = await caches.open(VERSION);
    await cache.addAll(FILES.map((file) => new Request(file, { cache: 'reload' })));
    await self.skipWaiting();
  })());
});

self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    for (const name of await caches.keys()) if (name !== VERSION) await caches.delete(name);
    await self.clients.claim();
  })());
});

/** The kept file, or null; a storage that does not work must not stop the app where there is a signal. */
async function kept(path) {
  try {
    return await (await caches.open(VERSION)).match(path) ?? null;
  } catch {
    return null;
  }
}

/** The browser may throw the kept files away and leave the worker. What is missing is put back. */
async function keep(path, answer) {
  try {
    await (await caches.open(VERSION)).put(path, answer);
  } catch { /* The next opening asks the server again. */ }
}

/**
 * The file from the server, not from the cache of the browser: Chromium would
 * let a new request wait there behind an older one that gets no answer.
 */
function load(path) {
  // Without a limit a lost request would hold the whole app for ever.
  const ending = new AbortController();
  setTimeout(() => ending.abort(), PATIENCE_MS);
  return fetch(path, { cache: 'no-store', signal: ending.signal });
}

self.addEventListener('fetch', (event) => {
  const { origin, pathname } = new URL(event.request.url);
  if (event.request.method !== 'GET' || origin !== location.origin || !FILES.includes(pathname)) return;
  event.respondWith((async () => {
    const file = await kept(pathname);
    if (file) return file;
    const answer = await load(pathname);
    if (answer.ok) event.waitUntil(keep(pathname, answer.clone()));
    return answer;
  })());
});
