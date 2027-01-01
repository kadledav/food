// Keeps the pages of the app in the phone, so that it opens at once and also
// without a signal. Data never go through here, only the files of the app. The
// server fills in both constants; a new version replaces all files together.

const VERSION = '{{version}}';
/** The SHA-256 of each file as this version has it; by it a lost one is put back. */
const FILES = JSON.parse('{{files}}');
const PAGE = '/';
/** So long nothing at all may come before what is waited for is given up. */
const SILENCE_MS = 20_000;

self.addEventListener('install', (event) => {
  event.waitUntil((async () => {
    // It may be left by a worker that was unregistered: written over it, all the
    // files are gone in WebKit.
    await caches.delete(VERSION);
    const cache = await caches.open(VERSION);
    await cache.addAll(Object.keys(FILES).map((file) => new Request(file, { cache: 'reload' })));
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

async function keep(path, answer) {
  try {
    await (await caches.open(VERSION)).put(path, answer);
  } catch { /* The next opening asks the server again. */ }
}

/** What is being waited for, and the timer that ends it. */
const waiting = new Set();
let silence = 0;

/**
 * Something has come, or is newly asked for. The limit is for all files
 * together: over a slow network one waits long for its turn behind the others,
 * and that is no reason to give it up. The pages count the silence too.
 */
async function heard() {
  clearTimeout(silence);
  silence = setTimeout(() => { for (const one of waiting) one.abort(); }, SILENCE_MS);
  for (const page of await self.clients.matchAll()) page.postMessage('coming');
}

const hashOf = async (parts) => {
  const hash = await crypto.subtle.digest('SHA-256', await new Blob(parts).arrayBuffer());
  return btoa(String.fromCharCode(...new Uint8Array(hash)));
};

/**
 * The file as the server has it now, with its hash. Not from the cache of the
 * browser: Chromium would let a new request wait there behind an older one that
 * gets no answer.
 */
async function load(path) {
  const ending = new AbortController();
  waiting.add(ending);
  heard();
  try {
    const file = await fetch(path, { cache: 'no-store', signal: ending.signal });
    const reader = file.clone().body.getReader();
    const parts = [];
    for (let part = await reader.read(); !part.done; part = await reader.read()) {
      heard();
      parts.push(part.value);
    }
    return { file, hash: await hashOf(parts) };
  } finally {
    waiting.delete(ending);
  }
}

/**
 * The browser may throw the kept files away and leave the worker, so a lost one
 * is put back. The server may already have another version, and files of two
 * versions do not work together.
 */
async function answer(path) {
  const there = await kept(path);
  if (there) return there;
  const isPage = path === PAGE;
  // Without a kept page the open one came from the server, and so does all of it.
  const isOfOurs = isPage || await kept(PAGE) !== null;
  const { file, hash } = await load(path);
  if (!isOfOurs) return file;
  if (hash === FILES[path]) await keep(path, file.clone());
  // The page itself is never refused, but then no kept file may get into it.
  else if (!isPage) return new Response('', { status: 409 });
  else if (file.ok) await caches.delete(VERSION).catch(() => {});
  return file;
}

self.addEventListener('fetch', (event) => {
  const { origin, pathname } = new URL(event.request.url);
  if (event.request.method !== 'GET' || origin !== location.origin || !Object.hasOwn(FILES, pathname)) return;
  event.respondWith(answer(pathname));
});

/**
 * The app has not started from the kept files. A spoilt or lost one is replaced
 * after the good one has come. Where the server has only another one, this
 * version cannot start any more, and the next page comes whole from the server;
 * not after `until`, for then that page may be on its way already.
 */
async function mend(until) {
  const found = await Promise.all(Object.keys(FILES).map(async (path) => {
    const there = await kept(path);
    return { path, mine: there && await hashOf([await there.blob()]) };
  }));
  for (const { path, mine } of found.filter(({ path, mine }) => mine !== FILES[path])) {
    const { file, hash } = await load(path);
    if (hash === FILES[path]) await keep(path, file);
    if (Date.now() > until) return;
    // The same as the kept one: something before the server changes it, and that is how it came.
    if (file.ok && hash !== FILES[path] && hash !== mine) {
      await caches.delete(VERSION);
      return;
    }
  }
}

self.addEventListener('message', (event) => {
  const done = () => event.ports[0].postMessage('done');
  event.waitUntil(mend(event.data.mendUntil).then(done, done));
});
