// What the phone itself keeps: what was not sent yet in IndexedDB, small things
// in localStorage. Either may be missing (private browsing, a full phone).

// The name is from the time when only meals were sent.
const STORE = 'meals';
const PATIENCE_MS = 3000;

const settled = (request) => new Promise((resolve, reject) => {
  request.onsuccess = () => resolve(request.result);
  request.onerror = () => reject(request.error);
});

/**
 * One transaction in a connection of its own: Safari drops connections of a
 * page that was in the background. It also may never answer, hence the limit.
 */
function transaction(mode, work) {
  const run = async () => {
    const opening = indexedDB.open('food', 1);
    opening.onupgradeneeded = () => opening.result.createObjectStore(STORE, { keyPath: 'key' });
    const db = await settled(opening);
    try {
      const change = db.transaction(STORE, mode);
      const done = new Promise((resolve, reject) => {
        change.oncomplete = resolve;
        change.onabort = () => reject(change.error);
      });
      const result = await settled(work(change.objectStore(STORE)));
      await done;
      return result;
    } finally {
      db.close();
    }
  };
  return Promise.race([
    run(),
    new Promise((_, reject) => { setTimeout(() => reject(new Error('IndexedDB does not answer')), PATIENCE_MS); }),
  ]);
}

export const storedJobs = () => transaction('readonly', (store) => store.getAll());
export const storeJob = (job) => transaction('readwrite', (store) => store.put(job));
export const forgetJob = (key) => transaction('readwrite', (store) => store.delete(key));

/** `name` is what it is, the value anything that JSON can hold. */
export function remember(name, value) {
  try {
    localStorage.setItem(`food.${name}`, JSON.stringify(value));
  } catch {
    // Only a convenience: without it the app asks the server.
  }
}

export function remembered(name) {
  try {
    return JSON.parse(localStorage.getItem(`food.${name}`));
  } catch {
    return null;
  }
}

/** Everything but what was not sent yet. */
export function forgetAll() {
  try {
    localStorage.clear();
  } catch {
    // Nothing could be written either.
  }
}
