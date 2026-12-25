// A note for a meal that was given to the model already, and the way back: the
// same in the phone, on the way, before its analysis, during it and after it.

import { cancel, confirmed, h, notice, sheet } from '../dom.js';
import { form } from '../form.js';
import { bringBack, deleteEntry, discard, entryOf, MEAL_JOBS, noteMeal, send, unsent } from '../queue.js';
import { forgetCaptured, noteAdded, noteThrown } from '../written.js';

/** It may become a correction, and those are not longer. */
const NOTE_CHARS = 200;

const noteOf = (id) => unsent('note').find(({ entry }) => entry.id === id);
/** The words for the entry that have not got to it yet, null when there are none. */
export const noteOnWay = ({ id }) => noteOf(id) ?? null;

/** `key` is of the job when the server did not have the meal yet, `id` of the entry when it did; it may have got there since. */
async function save({ key, id: known }, note) {
  noteAdded({ key, id: known });
  if (known === null && await noteMeal(key, note)) return true;
  const id = known ?? entryOf(key);
  if (id === null) return false;
  const old = noteOf(id);
  await send({ kind: 'note', entry: { id }, note, problem: null, code: null, tried: false }, old && { key: old.key });
  return true;
}

/** Asks for the note; `known` is the one that there is. */
export async function askNote({ key = null, id = null, note: known = '' }) {
  const text = h('textarea', { id: 'later-note', rows: 2, maxlength: NOTE_CHARS, enterkeyhint: 'done', autofocus: true, placeholder: 'třeba: jen půlka, bez omáčky', 'aria-label': 'Poznámka' }, known);
  await sheet('Poznámka k\u00a0jídlu', (close, leave) => [
    form({ button: 'Uložit', onsubmit: async () => {
      const words = text.value.trim();
      if (!words) {
        text.focus();
        return;
      }
      if (words !== known && !await save({ key, id }, words)) notice('Tohle jídlo už tu není.');
      close();
    } }, text),
    cancel(leave),
  ], { mayLeave: () => text.value.trim() === known || confirmed('Zahodit poznámku?', 'Jídlo zůstane zapsané bez ní.', 'Zahodit', 'Nechat') });
}

/** Takes back the meal of a job. One that has never left the phone can still be brought back. */
export async function undoJob(key, { title, date }) {
  const job = unsent(...MEAL_JOBS).find((one) => one.key === key);
  if (!job) return;
  forgetCaptured();
  // The change of the queue shows it.
  if (!job.tried) noteThrown({ title, date, restore: () => bringBack(job) });
  await discard(key);
}

/** Takes back an entry, for a few seconds with a way back where it stood. */
export async function undoEntry({ id, date, time, meal }, title) {
  const isSafe = await deleteEntry({ id, revision: null }, { kind: 'meal', title, moment: { date, time, meal } });
  if (!isSafe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo smaže.');
}
