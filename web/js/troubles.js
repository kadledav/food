// "Nesedlo mi to": the trouble of a meal, or one that only has a time. What
// waits in this phone counts at once.

import { together } from './amending.js';
import * as api from './api.js';
import { newKey } from './key.js';
import * as queued from './queue.js';
import { pick, saveOver } from './saved.js';

/** [number for the server, name for people] */
export const STRENGTHS = [[1, 'trochu'], [2, 'dost'], [3, 'hodně']];
export const STRONGEST = STRENGTHS.at(-1)[0];
export const strengthName = (strength) => STRENGTHS.find(([key]) => key === strength)?.[1] ?? null;
/** What to call a trouble in a list. */
export const TROUBLE = 'Potíže';

/** When something is written right now, or still on its way: later than anything the server has. */
export const JUST_NOW = Infinity;

const NOTHING_SAID = { strength: null, hours: null, note: '' };
/** What waits in this phone was written now. */
const WAITING = { written: JUST_NOW };
const jobOf = ({ id }) => queued.unsent('mark').find(({ entry }) => entry.id === id);

/** The trouble of a meal as the person left it, or null. */
export function troubleOf(entry) {
  const job = jobOf(entry);
  if (!job) return entry.trouble ?? null;
  if (!job.changes) return null;
  const known = { ...NOTHING_SAID, ...entry.trouble };
  return { ...known, ...(job.moved?.length > 0 ? together(known, job.changes) : job.changes), ...WAITING, key: job.key };
}

/** What the person should know about its way to the server: {key, state, problem}, or null. */
export function troubleOnWay(entry) {
  const job = jobOf(entry);
  return job && (job.problem || job.slow) ? { key: job.key, state: job.state, problem: job.problem } : null;
}

/** Marks the meal, or adds to what is said about it. Resolves to false when the phone could not store it. */
export async function markMeal(entry, changes) {
  const job = jobOf(entry);
  if (!job) return (await queued.send({ kind: 'mark', entry: { id: entry.id, date: entry.date, time: entry.time }, changes, marking: newKey(), undone: [] })).safe;
  // After an undo nothing of the first trouble comes back.
  if (!job.changes) return queued.revise(job.key, { changes: { ...NOTHING_SAID, ...changes }, marking: newKey() });
  return queued.revise(job.key, { changes: { ...job.changes, ...changes } });
}

/**
 * Gives the trouble `stored`, which stood alone, to a meal, with `about` it as the
 * person left it. It is one job, so neither of them can get lost: until the meal
 * has it, or when the meal is not there any more, the trouble stays where it is.
 */
export async function moveToMeal(entry, stored, about) {
  const job = jobOf(entry);
  if (!job) return (await queued.send({ kind: 'mark', entry: { id: entry.id, date: entry.date, time: entry.time }, changes: about, marking: newKey(), undone: [], moved: [stored.id] })).safe;
  const moved = [...job.moved ?? [], stored.id];
  if (!job.changes) return queued.revise(job.key, { changes: { ...NOTHING_SAID, ...about }, marking: newKey(), moved });
  return queued.revise(job.key, { changes: together({ ...NOTHING_SAID, ...entry.trouble, ...job.changes }, about), moved });
}

export async function unmarkMeal(entry) {
  const job = jobOf(entry);
  if (!job) await queued.send({ kind: 'mark', entry: { id: entry.id }, changes: null, marking: null, undone: [] });
  // What has never left the phone needs no taking back.
  else if (!entry.trouble && !job.tried) await queued.discard(job.key);
  else await queued.revise(job.key, { changes: null, marking: null, undone: [...job.undone, job.marking].filter(Boolean), moved: [] });
}

/** Those of a day without a meal, but for the ones being taken back or given to a meal. */
export const troublesOf = (day) => withoutGoing(day.troubles);
function withoutGoing(troubles = []) {
  const going = queued.unsent('takeback').map(({ what }) => what.trouble)
    .concat(queued.unsent('mark').filter(({ state }) => state !== 'refused').flatMap(({ moved = [] }) => moved));
  return troubles.filter(({ id, entry_id: entry }) => !going.includes(id) && !isGoing(entry));
}
/** Is the entry with this number being deleted? */
export const isGoing = (id) => id !== null && queued.unsent('takeback').some(({ entry }) => entry?.id === id);

/** The strongest ones of the week before this day, as the person left them. */
export const strongOf = (day) => withoutGoing(day.strong)
  .map((trouble) => (trouble.entry_id === null ? trouble : troubleOf({ id: trouble.entry_id, trouble }))).filter(Boolean);

/** All that wait in this phone; those of a meal have the time of the meal. */
export const waitingTroubles = () => [
  ...queued.unsent('trouble').map(({ key, about, moment }) => ({ ...NOTHING_SAID, ...about, ...moment, ...WAITING, key })),
  ...queued.unsent('mark').filter(({ changes }) => changes).map(({ key, entry: { date, time }, changes }) => ({ ...NOTHING_SAID, ...changes, date, time, ...WAITING, key })),
];

/** Takes back one without a meal that the server has. */
export const removeTrouble = ({ id, date, time }) => queued.send({ kind: 'takeback', what: { trouble: id, title: TROUBLE, moment: { date, time } }, entry: null });

/**
 * Saves one without a meal over the one that was shown, `content` is all of it.
 * Throws `Changed` when somebody else changed it meanwhile.
 */
export const rewriteTrouble = ({ id, revision, date }, content) => saveOver({
  revision,
  sent: content,
  save: () => api.changeTrouble(id, { revision, ...content }),
  // It is on the day where it was, or where an earlier try has moved it.
  load: async () => pick((await Promise.all([...new Set([date, content.date])].map((day) => api.troubles(day, day)))).flat(), id, 'Tenhle záznam tu už není, někdo ho mezitím smazal nebo přesunul.'),
});
