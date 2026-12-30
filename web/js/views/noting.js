// A note for a meal that was given to the model already, and the way back: the
// same in the phone, on the way, before its analysis, during it and after it.
// What it leads to the server says in `on_note` of the entry.

import { cancel, confirmed, h, notice, sheet } from '../dom.js';
import { form } from '../form.js';
import { bringBack, deleteEntry, discard, entryOf, MEAL_JOBS, noteMeal, send, unsent } from '../queue.js';
import { forgetCaptured, noteAdded, noteThrown } from '../written.js';

const NOTE_CHARS = 500;
/** One that only corrects the values is a sentence. */
const SENTENCE_CHARS = 200;

/** What becomes of the values, said before the note is saved; nothing while there are none. */
const effectOf = ({ on_note: leads, analysis }) => ({
  estimate: analysis?.photo ? 'Jídlo se rozpozná znovu z\u00a0fotky a\u00a0poznámky a\u00a0nahradí to, co je tu teď.' : 'Hodnoty se odhadnou znovu podle toho, co napíšeš.',
  either: 'Hodnoty jsou upravené, proto se změní jen to, co napíšeš, a\u00a0zbytek zůstane.',
  correction: 'Změní se jen to, co napíšeš, zbytek zůstane.',
})[leads];
const WAY_BACK = 'Vrátit to jde po otevření jídla.';
/** The note that a new one would replace; a correction is only about what is different. */
export const noteIn = ({ on_note: leads, analysis }) => (leads === 'estimate' ? analysis.note : '');

const noteOf = (id) => unsent('note').find(({ entry }) => entry.id === id);
/** The words for the entry that have not got to it yet, null when there are none. */
export const noteOnWay = ({ id }) => noteOf(id) ?? null;

/** `key` is of the job when the server did not have the meal yet, `id` of the entry when it did; it may have got there since. */
async function save({ key, id: known }, note, anew) {
  noteAdded({ key, id: known });
  if (known === null && await noteMeal(key, note)) return true;
  const id = known ?? entryOf(key);
  if (id === null) return false;
  const old = noteOf(id);
  await send({ kind: 'note', entry: { id }, note, anew, problem: null, code: null, tried: false }, old && { key: old.key });
  return true;
}

/** Asks for the note; `known` is the one that there is, `entry` the meal once it has values. */
export async function askNote({ key = null, id = null, note: known = '', entry = null }) {
  const isSentence = ['either', 'correction'].includes(entry?.on_note);
  // A day kept by an older version does not say it.
  const effect = entry && effectOf(entry);
  const isRefused = noteOf(id)?.state === 'refused';
  const text = h('textarea', { id: 'later-note', rows: 2, maxlength: isSentence ? SENTENCE_CHARS : NOTE_CHARS, enterkeyhint: 'done', autofocus: true, placeholder: 'třeba: je to kuře, bez omáčky', 'aria-label': 'Poznámka' }, known);
  await sheet('Poznámka k\u00a0jídlu', (close, leave) => {
    const submit = async (anew) => {
      const words = text.value.trim();
      if (!words) {
        text.focus();
        return;
      }
      // The same words again are worth sending only when they were refused, or lead to something else.
      if ((words !== known || isRefused || anew) && !await save({ key, id }, words, anew)) notice('Tohle jídlo už tu není.');
      close();
    };
    return [
      form({ button: 'Uložit', onsubmit: () => submit(false) }, text, effect && h('p', { class: 'hint' }, `${effect} ${WAY_BACK}`)),
      entry?.on_note === 'either' && form({ button: 'Rozpoznat znovu', quiet: true, onsubmit: () => submit(true) },
        h('p', { class: 'hint' }, `Rozpoznání znovu začne od začátku ${entry.analysis.photo ? 'z\u00a0fotky a\u00a0poznámky' : 'z\u00a0toho, co napíšeš,'} a\u00a0nahradí i\u00a0tvoje úpravy.`)),
      cancel(leave),
    ].filter(Boolean);
  }, { mayLeave: () => text.value.trim() === known || confirmed('Zahodit poznámku?', 'Jídlo zůstane zapsané bez ní.', 'Zahodit', 'Nechat') });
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
