// Keeps the pages of the app in the phone, so that it opens at once and also
// without a signal. Data never go through here, only the files of the app. The
// server fills in both constants; a new version replaces all files together.

const VERSION = '{{version}}';
const FILES = ['{{files}}'];

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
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

/**
 * The same answer made anew from all its content. Chromium sometimes gives up
 * the kept answer itself when it is busy, a few modules at once, and the page
 * then stays blank.
 */
async function whole(file) {
  const { status, statusText, headers } = file;
  return new Response(await file.blob(), { status, statusText, headers });
}

self.addEventListener('fetch', (event) => {
  const { origin, pathname } = new URL(event.request.url);
  if (event.request.method !== 'GET' || origin !== location.origin || !FILES.includes(pathname)) return;
  event.respondWith((async () => {
    const cache = await caches.open(VERSION);
    const file = await cache.match(pathname);
    return file ? whole(file) : fetch(event.request);
  })());
});
