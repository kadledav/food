// A number that there is one a day of, like the weight. It always goes through
// the queue, one request after another: so the last one that was entered is the
// last one that comes to the server. One that waited in the phone must not
// quietly replace what another device wrote meanwhile.

import { ApiError } from './api.js';
import { remember, remembered } from './device.js';
import { confirmed } from './dom.js';
import { discard, queue, revise, send, tryAgain, unsent } from './queue.js';

/** So long the person waits for the server, then the number waits alone. */
const PATIENCE_MS = 5000;
/** For so many days the phone remembers what was entered in it. */
const MOST_DAYS = 30;

/** What to ask when another device wrote something else: `write` words a number, `it` is "ji" or "ho". */
export const askChanged = (write, it) => (value, instead) => ({
  ask: value === null ? `Přesto ${it} smazat?` : `${instead === null ? 'Uložit' : 'Přepsat na'} ${write(value)}?`,
  yes: value === null ? 'Ano, smazat' : instead === null ? 'Ano, uložit' : 'Ano, přepsat', no: 'Nechat', agreed: { known: instead },
});

/**
 * The way of one kind of numbers: `kind` of its jobs, `unit` the name of the
 * number in them, null in a job for a deletion. `memory` is where the phone
 * notes what was entered. `questions` are what the person can answer when the
 * server did not take it, by the `code` of the job, from the number and what
 * the server has instead: `ask` in a dialog, `yes` on the button, and what that
 * changes. `invalid` says what is no number.
 */
export function dated({ kind, unit, memory, questions, invalid }) {
  const questionOf = (job) => questions[job.code]?.(job[unit], job.instead) ?? null;
  /** Those that wait in this phone: {key, date, state, problem, code} of each and its number. */
  const waiting = () => unsent(kind);

  /**
   * What was entered in this phone, by the day: the stored number and all after
   * it. One of these may come to the server late, which is no news.
   */
  const enteredOn = (date) => remembered(memory)?.[date] ?? [];
  const noteEntered = (date, numbers) => {
    const others = Object.entries(remembered(memory) ?? {}).filter(([one]) => one !== date).slice(1 - MOST_DAYS);
    remember(memory, Object.fromEntries([...others, [date, numbers]]));
  };
  queue.addEventListener('sent', ({ detail: { job } }) => { if (job.kind === kind) noteEntered(job.date, [job[unit]]); });

  /** Hands it over; one of the same day that still waits becomes this one. Resolves to its key. */
  const handOver = async (date, content) => {
    const [former] = waiting().filter((job) => job.date === date);
    if (!former) return (await send({ kind, date, ...content })).key;
    // An earlier request may still get there.
    await revise(former.key, content);
    return former.key;
  };

  /** Resolves to `stored`, `waiting`, or to the job when the server did not take it. */
  const outcome = (key) => {
    const done = new AbortController();
    const { signal } = done;
    return new Promise((resolve) => {
      const look = () => {
        const job = waiting().find((one) => one.key === key);
        if (!job) resolve('stored');
        else if (job.state === 'refused') resolve(job);
        else if (job.problem) resolve('waiting');
      };
      queue.addEventListener('change', look, { signal });
      queue.addEventListener('logout', () => resolve('waiting'), { signal });
      setTimeout(resolve, PATIENCE_MS, 'waiting');
      look();
    }).finally(() => done.abort());
  };

  return {
    unsent: waiting,
    /** Those that wait for a word of the person. */
    doubtful: () => waiting().filter(({ state }) => state === 'refused'),
    drop: discard,
    /** What to call the button that sends a refused one again; null when that would end the same. */
    againWords: (job) => questionOf(job)?.yes ?? null,
    resend: (job) => tryAgain(job.key, questionOf(job)?.agreed),
    /**
     * Stores it, null deletes it. A doubtful one is stored only when the person
     * confirms it. Without a signal it waits in the phone. `known` is the number
     * of that day that is being corrected, `seen` others that the person knows
     * about. Resolves to `stored`, `waiting` or `refused`.
     */
    store: async (date, number, { known = null, seen = [] } = {}) => {
      if (number !== null && !Number.isFinite(number)) throw new ApiError(invalid, 422);
      const entered = enteredOn(date);
      noteEntered(date, [...entered, number]);
      let content = { [unit]: number, sure: false, known, own: [...entered, ...seen] };
      for (;;) {
        const result = await outcome(await handOver(date, content));
        if (typeof result === 'string') return result;
        // The question is asked here, so it does not wait anywhere else.
        await discard(result.key);
        const question = questionOf(result);
        if (!question) throw new ApiError(result.problem, 422);
        if (!await confirmed(question.ask, result.problem, question.yes, question.no)) return 'refused';
        content = { ...content, ...question.agreed };
      }
    },
  };
}
