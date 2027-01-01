// Keeps the pages of the app in the phone, so that it opens at once and also
// without a signal. Data never go through here, only the files of the app. The
// server fills in both constants; a new version replaces all files together.

const VERSION = '{{version}}';
const FILES = ['{{files}}'];

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    // It may be left by a worker that was unregistered: when it is written over
    // in WebKit, all the files are gone. Mostly there is none, so a refusal stops nothing.
    await caches.delete(VERSION).catch(() => {});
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

/** The kept file, or nothing: a storage that refuses must not stop the app where there is a signal. */
async function kept(pathname) {
  try {
    const file = await (await caches.open(VERSION)).match(pathname);
    return file && await whole(file);
  } catch {
    return undefined;
  }
}

self.addEventListener('fetch', (event) => {
  const { origin, pathname } = new URL(event.request.url);
  if (event.request.method !== 'GET' || origin !== location.origin || !FILES.includes(pathname)) return;
  event.respondWith(kept(pathname).then((file) => file ?? fetch(event.request)));
});
