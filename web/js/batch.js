// More photos at once from the gallery. Each is made small one after another
// and kept in the phone as a draft of its own, so nothing that is ready can be
// lost. Those that were taken together are one meal unless the person says
// otherwise. Once they are confirmed each meal goes to the queue as one job with
// all of its photos, under the key that its first one has had from the beginning,
// so none can be written twice.

import { ApiError } from './api.js';
import { remember, remembered } from './device.js';
import { now } from './format.js';
import { reduced } from './picture.js';
import { changeDraft, dropDraft, keepDraft, leftDrafts, sendDrafts } from './queue.js';
import { takenAt } from './taken.js';
import { kindAt } from './when.js';

/** At once; more of them nobody would look through. */
export const MOST_PHOTOS = 10;
/** Of one meal; the server takes no more. */
export const MOST_OF_MEAL = 4;
/** Photos so near to the first one are offered as one meal. */
const TOGETHER_MS = 20 * 60_000;
/** Farther from each other nobody is asked whether it was one meal. */
const JOINABLE_MS = 3 * 3_600_000;
/**
 * The kind of the drafts; `taken` is null when nobody knows it. What the person
 * chose: `apart` that each photo of its group is another meal, `joined` that its
 * group belongs to the one before, `out` that it is not to be written.
 */
const KIND = 'photo';

/** Tells `change` while the photos are being made ready. */
export const batch = new EventTarget();
/** {count, done, failed, extra, stopped} of the photos that are being made ready, or were in this page; null without any. */
let preparing = null;
/** Ends when nothing is being made ready any more. */
let ready = Promise.resolve();

/** {count, done, failed, extra}: `failed` could not be opened, `extra` were over the most at once. */
export const progress = () => preparing;
export const isPreparing = () => preparing !== null && preparing.done < preparing.count;

/** How many photos were chosen but not made ready before the page went away. */
export function interrupted() {
  if (preparing) return 0;
  const { count = 0, done = 0 } = remembered('photos') ?? {};
  return count - done;
}
export const forgetInterrupted = () => remember('photos', null);

/** A camera with a wrong clock says nothing. */
const believable = (taken) => (taken && taken.date <= now().date ? taken : null);

/** `date` is the day the person looks at: the first guess where a photo does not say its own. */
export function addPhotos(files, date) {
  const chosen = files.slice(0, MOST_PHOTOS);
  const mine = { count: chosen.length, done: 0, failed: 0, extra: files.length - chosen.length, stopped: false };
  preparing = mine;
  ready = ready.then(() => prepare(mine, chosen, date));
}

/** One at a time: a phone has no memory for ten large photos. */
async function prepare(mine, files, date) {
  const note = () => {
    remember('photos', mine.done < mine.count ? { count: mine.count, done: mine.done } : null);
    batch.dispatchEvent(new Event('change'));
  };
  note();
  for (const [place, file] of files.entries()) {
    if (mine.stopped) return;
    try {
      const taken = believable(await takenAt(file));
      const { small, large } = await reduced(file);
      const pictures = { small: await small.arrayBuffer(), large: await large.arrayBuffer() };
      if (mine.stopped) return;
      await keepDraft({ kind: KIND, place, note: '', taken, moment: taken ?? { date }, apart: false, joined: false, out: false, ...pictures });
    } catch (problem) {
      if (!(problem instanceof ApiError)) console.error(problem);
      mine.failed += 1;
    }
    mine.done += 1;
    note();
  }
}

/** Is there something that was chosen and not decided yet? */
export const hasPhotos = async () => interrupted() > 0 || (await leftDrafts(KIND)).length > 0;

const instant = ({ date, time }) => new Date(`${date}T${time}`).getTime();
/** Has the person, or the photo, said when it was? */
export const isKnown = ({ time = '', meal = '' }) => time !== '' || meal !== '';

/**
 * The photos in groups that may be one meal, from the oldest; those that do not
 * say when they were taken are one group at the beginning. A group is
 * {photos, isTimeless}. A group that the person joined to the one before is a
 * part of it.
 */
async function near() {
  const photos = (await leftDrafts(KIND)).sort((a, b) => a.created - b.created || a.place - b.place);
  const timeless = photos.filter(({ taken }) => !taken);
  const groups = [];
  for (const photo of photos.filter(({ taken }) => taken).sort((a, b) => instant(a.taken) - instant(b.taken))) {
    const last = groups.at(-1);
    if (last && instant(photo.taken) - instant(last.photos[0].taken) <= TOGETHER_MS) last.photos.push(photo);
    else groups.push({ photos: [photo], isTimeless: false });
  }
  return [...(timeless.length > 0 ? [{ photos: timeless, isTimeless: true }] : []), ...groups].reduce((all, group) => {
    if (all.length > 0 && group.photos.some(({ joined }) => joined)) {
      all.at(-1).photos.push(...group.photos);
      all.at(-1).isTimeless = false;
    } else all.push(group);
    return all;
  }, []);
}

const whole = ({ date, time = '', meal = '' }) => ({ date, time, meal: meal || (time && kindAt(time)) });

const written = (photos) => photos.filter(({ out }) => !out);
/** What is known about any of them counts for all. */
const momentOfAll = (photos) => whole((photos.find(({ moment, out }) => !out && isKnown(moment)) ?? written(photos)[0] ?? photos[0]).moment);

/**
 * What would be written, meal by meal: {photos, moment, isTimeless, group,
 * isDivided, isTooMany}. `moment` is {date, time, meal}, the last two empty when
 * nobody knows them. `group` are all photos that were together before the person
 * took them apart (`isDivided`). `isTooMany`: they are together, but one meal
 * cannot have so many, so each will be one.
 */
export async function meals() {
  return (await near()).flatMap(({ photos, isTimeless }) => {
    const isApart = photos.length > 1 && photos.some(({ apart }) => apart);
    // When it was is asked only once, for all of them.
    const isDivided = isApart && isKnown(momentOfAll(photos));
    return (isDivided ? photos.map((photo) => [photo]) : [photos]).map((some) => ({
      photos: some, isTimeless, group: photos, isApart, isDivided, isTooMany: written(some).length > MOST_OF_MEAL, moment: momentOfAll(some),
    }));
  });
}

/** How many entries, each with one analysis, will come of these meals. */
export const countWritten = (some) => some.reduce((sum, { photos, isTooMany }) => sum + (isTooMany ? written(photos).length : Math.min(1, written(photos).length)), 0);

/** May this meal be offered as a part of the one `before` it? */
export function canJoin(one, before) {
  if (one.group === before.group || one.isApart || before.isApart || one.photos.length + before.photos.length > MOST_OF_MEAL) return false;
  const [last, first] = [before.photos.at(-1).taken, one.photos[0].taken];
  return !last || instant(first) - instant(last) <= JOINABLE_MS;
}

/** Changes the drafts of these photos; {moment}, {out}, {apart} or {joined}. */
export async function change(photos, changes) {
  for (const photo of photos) await changeDraft(photo, changes);
}

/** As one meal; resolves as `sendDrafts`, to null when all of them were sent by another tab. */
async function sendMeal(photos, moment) {
  if (photos.length === 0) return null;
  const more = photos.slice(1).map(({ small, large }) => ({ small, large }));
  const sent = await sendDrafts({ kind: 'meal', moment, more, apart: undefined, joined: undefined, out: undefined, place: undefined }, photos);
  if (sent) return sent;
  const left = new Set((await leftDrafts(KIND)).map(({ key }) => key));
  const rest = photos.filter(({ key }) => left.has(key));
  return rest.length < photos.length ? sendMeal(rest, moment) : null;
}

/**
 * Hands all over to the queue, but for those left out: each meal as one job with
 * its photos. The drafts of the photos end in the same moment in which the job is
 * kept, so when the page goes away in the middle, the rest is still here as it
 * was. Resolves to {moments, safe}, a moment for each meal.
 */
export async function sendAll() {
  await ready;
  const chosen = await meals();
  const moments = [];
  let safe = true;
  for (const { photos, moment, isTooMany } of chosen) {
    for (const photo of photos.filter(({ out }) => out)) await dropDraft(photo);
    const all = written(photos);
    for (const some of isTooMany ? all.map((photo) => [photo]) : [all]) {
      const sent = await sendMeal(some, moment);
      if (!sent) continue;
      safe &&= sent.safe;
      moments.push(moment);
    }
  }
  preparing = null;
  forgetInterrupted();
  return { moments, safe };
}

/** Throws all of them away; in the gallery they stay. */
export async function dropAll() {
  if (preparing) preparing.stopped = true;
  await ready;
  for (const photo of await leftDrafts(KIND)) await dropDraft(photo);
  preparing = null;
  forgetInterrupted();
}
