// Copies of a written meal on other days, made in this phone. Each is a job of
// the queue with a key of its own. They are remembered for a day, so that after
// a lost answer, a closed sheet or a reload the same is not written again.

import * as api from './api.js';
import { remember, remembered } from './device.js';
import { isSame, portionOf } from './portion.js';
import { discard, queue, send, takeBack, tryAgain, unsent } from './queue.js';

const KEPT_MS = 86_400_000;

/** [{of, key, title, date, time, entry, made}]: `of` and `entry` are numbers of entries, the latter null until the server confirms it. */
const all = () => (remembered('copies') ?? []).filter(({ made }) => Date.now() - made < KEPT_MS);
const change = (key, changes) => remember('copies', all().map((copy) => (copy.key === key ? { ...copy, ...changes } : copy)));
const forget = (key) => remember('copies', all().filter((copy) => copy.key !== key));

/** From the oldest day: {key, date, state, problem, hopeless}, `state` is `written`, `waiting` or `refused`. */
export function copiesOf(id) {
  const jobs = unsent('again');
  return all().filter(({ of }) => of === id).map(({ key, date, entry }) => {
    const job = jobs.find((one) => one.key === key);
    if (job) return { key, date, state: job.state === 'refused' ? 'refused' : 'waiting', problem: job.problem, hopeless: job.code === 'gone' };
    return { key, date, state: entry === null ? 'gone' : 'written', problem: null, hopeless: false };
  }).filter(({ state }) => state !== 'gone').sort((a, b) => a.date.localeCompare(b.date));
}

/**
 * `entry` is copied as it is, or `factor` of its `portion`. Resolves to false
 * when the phone could not store the copies.
 */
export async function copyTo(dates, entry, factor = entry.portion) {
  const { id, title, flags, totals, time, meal } = entry;
  const part = isSame(factor, entry.portion) ? { factor: null } : { factor, food: { title, flags, items: portionOf(entry).items } };
  let safe = true;
  for (const date of dates) {
    const job = await send({ kind: 'again', source: { entry: id }, title, totals, ...part, moment: { date, time, meal } });
    remember('copies', [...all(), { of: id, key: job.key, title, date, time, entry: null, made: Date.now() }]);
    safe &&= job.safe;
  }
  return safe;
}

export async function takeBackCopies(id) {
  for (const { key, title, date, time, entry } of all().filter(({ of }) => of === id)) {
    forget(key);
    if (entry !== null) await takeBack({ id: entry }, { kind: 'again', title, moment: { date, time } });
    // By the key, so it does not matter whether the server has it already.
    else await discard(key);
  }
}

export const tryCopiesAgain = async (id) => {
  for (const { key, state, hopeless } of copiesOf(id)) if (state === 'refused' && !hopeless) await tryAgain(key);
};

/** Some may have been deleted or moved elsewhere. Without a signal the last known holds. */
export async function checkCopies(id) {
  await Promise.all(all().filter(({ of, entry }) => of === id && entry !== null).map(async ({ key, entry }) => {
    try {
      const { date, time } = await api.entry(entry);
      change(key, { date, time });
    } catch (problem) {
      if (problem.status === 404) forget(key);
      else if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
    }
  }));
}

queue.addEventListener('sent', ({ detail: { job, result } }) => { if (job.kind === 'again') change(job.key, { entry: result.id }); });
queue.addEventListener('gone', ({ detail: { job } }) => forget(job.key));
