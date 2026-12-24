// More photos of meals at once from the gallery. Each is made small one after
// another and kept in the phone as a draft of its own, so nothing that is ready
// can be lost. Once they are confirmed each goes to the queue as a meal, under
// the key that it has had from the beginning, so none can be written twice.

import { ApiError } from './api.js';
import { remember, remembered } from './device.js';
import { now } from './format.js';
import { reduced } from './picture.js';
import { dropDraft, keepDraft, leftDrafts, send } from './queue.js';
import { takenAt } from './taken.js';
import { kindAt } from './when.js';

/** At once; more of them nobody would look through. */
export const MOST_PHOTOS = 10;
/** Photos so near to the first one are offered as one meal. */
const TOGETHER_MS = 20 * 60_000;
/** The kind of the drafts; `taken` is null when nobody knows it, `apart` and `out` are what the person chose. */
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
      await keepDraft({ kind: KIND, place, note: '', taken, moment: taken ?? { date }, apart: false, out: false, ...pictures });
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
 * {photos, isTimeless}.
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
  return [...(timeless.length > 0 ? [{ photos: timeless, isTimeless: true }] : []), ...groups];
}

const whole = ({ date, time = '', meal = '' }) => ({ date, time, meal: meal || (time && kindAt(time)) });

/**
 * What would be written, meal by meal: {photos, moment, isTimeless, isDivided}.
 * `moment` is {date, time, meal}, the last two empty when nobody knows them.
 * `isDivided`: it was one group and the person took it apart.
 */
export async function meals() {
  return (await near()).flatMap(({ photos, isTimeless }) => {
    const isDivided = photos.some(({ apart }) => apart);
    return (isDivided ? photos.map((photo) => [photo]) : [photos]).map((some) => ({
      photos: some, isTimeless, isDivided, moment: whole((some.find(({ out }) => !out) ?? some[0]).moment),
    }));
  });
}

/** Changes the drafts of these photos; {moment}, {out} or {apart}. */
export async function change(photos, changes) {
  for (const photo of photos) await keepDraft(changes, photo);
}

/** One meal again out of what was taken apart: all that `photo` was together with. */
export async function join(photo) {
  const group = (await near()).find(({ photos }) => photos.some(({ key }) => key === photo.key));
  if (group) await change(group.photos, { apart: false });
}

/**
 * Hands all over to the queue, but for those left out. A photo is one meal of
 * the queue; those of one meal have its time and its kind. When the page goes
 * away in the middle, the rest is still here as it was. Resolves to
 * {moments, safe}.
 */
export async function sendAll() {
  await ready;
  const chosen = await meals();
  const moments = [];
  let safe = true;
  for (const { photos, moment } of chosen) {
    for (const photo of photos) {
      if (photo.out) {
        await dropDraft(photo);
        continue;
      }
      const sent = await send({ kind: 'meal', moment, apart: undefined, out: undefined, place: undefined }, photo);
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
