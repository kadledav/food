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
      // A request that fails first says why.
      done.catch(() => {});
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
export const storedJob = (key) => transaction('readonly', (store) => store.get(key));
/** The drafts whose keys are in `absorbed` have become a part of the job, so they go in the same moment in which it is stored. */
export const storeJob = (job) => transaction('readwrite', (store) => {
  for (const key of job.absorbed ?? []) store.delete(key);
  return store.put(job);
});
/**
 * Puts `job`, or nothing, where the drafts with these keys are, unless one of
 * them is a draft no more: another tab has sent it or dropped it. Then nothing
 * changes and it resolves to false.
 */
export async function replaceDrafts(keys, job = null) {
  let isLeft = true;
  await transaction('readwrite', (store) => {
    const found = keys.map((key) => store.get(key));
    // They answer in their order, so with the last one all are known.
    found.at(-1).addEventListener('success', () => {
      isLeft = found.every(({ result }) => result?.state === 'draft');
      if (!isLeft) return;
      for (const key of keys) store.delete(key);
      if (job) store.put(job);
    });
    return found.at(-1);
  });
  return isLeft;
}
export function forgetJob(key, absorbed = []) {
  forgetLeaving(key);
  return transaction('readwrite', (store) => {
    for (const other of absorbed) store.delete(other);
    return store.delete(key);
  });
}

/** What a page that is just going away has no time to store there: in localStorage, so without the pictures. */
const LEAVING = 'food.leaving';
const left = () => {
  try {
    return JSON.parse(localStorage.getItem(LEAVING)) ?? [];
  } catch {
    return [];
  }
};
export function storeLeaving({ small, large, more, ...job }) {
  try {
    localStorage.setItem(LEAVING, JSON.stringify([...left().filter(({ key }) => key !== job.key), { ...job, isPictured: Boolean(small) }]));
  } catch {
    // Then only the last words are lost.
  }
}
export function forgetLeaving(key) {
  const rest = left().filter((job) => job.key !== key);
  try {
    if (rest.length > 0) localStorage.setItem(LEAVING, JSON.stringify(rest));
    else localStorage.removeItem(LEAVING);
  } catch {
    // Nothing could be written either.
  }
}
/** Puts them to the `stored` ones, with their pictures, unless these are newer or in another state. */
export async function withLeft(stored) {
  const known = new Map(stored.map((job) => [job.key, job]));
  for (const { isPictured, ...job } of left()) {
    const before = known.get(job.key);
    const isOver = before && (before.state !== job.state || (before.turn ?? 0) >= job.turn);
    if (isOver || (isPictured && !before?.small)) {
      forgetLeaving(job.key);
      continue;
    }
    const whole = { small: null, large: null, ...before, ...job };
    known.set(job.key, whole);
    await storeJob(whole).then(() => forgetLeaving(job.key), () => {});
  }
  return [...known.values()];
}

/** Whose things `remember` works with; two tabs may belong to two people. */
let owner = null;
/** Who is logged in is the only thing that belongs to nobody. */
const SESSION = 'food.session';
const placeOf = (name) => (name === 'session' ? SESSION : `food.${owner}.${name}`);

export function rememberFor(user) {
  owner = user;
  if (user !== null && remembered('session')?.user.id === user) adopt();
}

/** Version 0.1 kept things without their owner: whoever was logged in. */
function adopt() {
  for (const name of ['day', 'strip', 'portions', 'chosen']) {
    try {
      const value = localStorage.getItem(`food.${name}`);
      if (value === null) continue;
      localStorage.setItem(placeOf(name), value);
      localStorage.removeItem(`food.${name}`);
    } catch {
      // Only a convenience, like everything here.
    }
  }
}

/** `name` is what it is, the value anything that JSON can hold. */
export function remember(name, value) {
  try {
    localStorage.setItem(placeOf(name), JSON.stringify(value));
  } catch {
    // Only a convenience: without it the app asks the server.
  }
}

export function remembered(name) {
  try {
    return JSON.parse(localStorage.getItem(placeOf(name)));
  } catch {
    return null;
  }
}

/** Copies of what the server said, only to have something to show before it answers. */
const COPIES = ['day', 'strip', 'repertoire', 'eaten', 'answers', 'overview'];

export function forgetCopies() {
  try {
    for (const name of COPIES) localStorage.removeItem(placeOf(name));
  } catch {
    // Nothing could be written either.
  }
}

/** Everything of the others, and all when nobody is logged in; but not what was not sent yet. */
export function forgetOthers() {
  try {
    for (const place of Object.keys(localStorage)) {
      if (place === LEAVING) continue;
      if (owner === null || (place !== SESSION && !place.startsWith(placeOf('')))) localStorage.removeItem(place);
    }
  } catch {
    // Nothing could be written either.
  }
}
