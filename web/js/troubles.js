// "Nesedlo mi to": the trouble of a meal, or one that only has a time. What
// waits in this phone counts at once.

import * as api from './api.js';
import { newKey } from './key.js';
import * as queued from './queue.js';
import { pick, saveOver } from './saved.js';

/** [number for the server, name for people] */
export const STRENGTHS = [[1, 'trochu'], [2, 'dost'], [3, 'hodně']];
export const strengthName = (strength) => STRENGTHS.find(([key]) => key === strength)?.[1] ?? null;
/** What to call a trouble in a list. */
export const TROUBLE = 'Potíže';

const NOTHING_SAID = { strength: null, hours: null, note: '' };
const jobOf = ({ id }) => queued.unsent('mark').find(({ entry }) => entry.id === id);

/** The trouble of a meal as the person left it, or null. */
export function troubleOf(entry) {
  const job = jobOf(entry);
  if (!job) return entry.trouble ?? null;
  return job.changes && { ...NOTHING_SAID, ...entry.trouble, ...job.changes };
}

/** What the person should know about its way to the server: {key, state, problem}, or null. */
export function troubleOnWay(entry) {
  const job = jobOf(entry);
  return job && (job.problem || job.slow) ? { key: job.key, state: job.state, problem: job.problem } : null;
}

/** Marks the meal, or adds to what is said about it. Resolves to false when the phone could not store it. */
export async function markMeal(entry, changes) {
  const job = jobOf(entry);
  if (!job) return (await queued.send({ kind: 'mark', entry: { id: entry.id }, changes, marking: newKey(), undone: [] })).safe;
  // After an undo nothing of the first trouble comes back.
  if (!job.changes) return queued.revise(job.key, { changes: { ...NOTHING_SAID, ...changes }, marking: newKey() });
  return queued.revise(job.key, { changes: { ...job.changes, ...changes } });
}

export async function unmarkMeal(entry) {
  const job = jobOf(entry);
  if (!job) await queued.send({ kind: 'mark', entry: { id: entry.id }, changes: null, marking: null, undone: [] });
  // What has never left the phone needs no taking back.
  else if (!entry.trouble && !job.tried) await queued.discard(job.key);
  else await queued.revise(job.key, { changes: null, marking: null, undone: [...job.undone, job.marking].filter(Boolean) });
}

/** Those of a day without a meal, but for the ones being taken back. */
export function troublesOf(day) {
  const going = queued.unsent('takeback').map(({ what }) => what.trouble);
  return (day.troubles ?? []).filter(({ id }) => !going.includes(id));
}

/** All of a day without a meal, with those that wait in this phone; `day` may not be known. */
export const troublesNow = (date, day) => [
  ...queued.unsent('trouble').filter(({ moment }) => moment.date === date).map(({ about, moment }) => ({ ...NOTHING_SAID, ...about, ...moment })),
  ...(day ? troublesOf(day) : []),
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
