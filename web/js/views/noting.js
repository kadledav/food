// A note for a meal that was given to the model already, and the way back: the
// same in the phone, on the way, before its analysis, during it and after it.
// What it leads to the server says in `on_note` of the entry, the sheet tells it
// to the person, and just that is asked for: see `mode` in amending.js.

import { isWaiting, knownEntry } from '../diary.js';
import { cancel, confirmed, h, notice, sheet } from '../dom.js';
import { form } from '../form.js';
import { status } from '../parts.js';
import { bringBack, deleteEntry, discard, entryOf, MEAL_JOBS, noteMeal, send, unsent } from '../queue.js';
import { forgetCaptured, noteAdded, noteThrown } from '../written.js';

const NOTE_CHARS = 500;
/** One that only corrects the values is a sentence. */
const SENTENCE_CHARS = 200;

const anewFrom = ({ analysis }) => (analysis?.photo ? 'Jídlo se rozpozná znovu z\u00a0fotky a\u00a0poznámky a\u00a0nahradí to, co je tu teď' : 'Hodnoty se odhadnou znovu jen podle toho, co tu bude napsané');
/** What becomes of the values, said before the note is saved; nothing while there are none. */
const effectOf = (entry) => ({
  estimate: `${anewFrom(entry)}.`,
  unsure: `${anewFrom(entry)}${entry.analysis?.photo ? '' : ', a\u00a0nahradí ty, co jsou tu teď'}, i\u00a0tvoje úpravy, jestli tu nějaké jsou.`,
  either: 'Hodnoty jsou upravené, proto se změní jen to, co napíšeš, a\u00a0zbytek zůstane.',
  correction: 'Změní se jen to, co napíšeš, zbytek zůstane.',
})[leadsTo(entry)];
const WAY_BACK = 'Vrátit to jde na obrazovce jídla.';

const noteOf = (id) => unsent('note').find(({ entry }) => entry.id === id);
/** The words for the entry that have not got to it yet, {key, text, problem, isRefused}; null when there are none. */
export function noteOnWay({ id }) {
  const job = noteOf(id);
  return job ? { key: job.key, text: job.note, problem: job.problem, isRefused: job.state === 'refused' } : null;
}
/** Would the meal be recognised anew by a note, so that it is the way to put a wrong one right? */
export const isNoteBest = ({ on_note: leads }) => ['estimate', 'unsure'].includes(leads);
/** What a note would do now. Words that were written only to add something stay so. */
function leadsTo(entry) {
  const job = noteOf(entry.id);
  return isNoteBest(entry) && job && !['estimate', 'anew'].includes(job.mode) ? 'correction' : entry.on_note;
}
/** Would a new note stand for all that was said? Of a meal without values it always does. */
const isWhole = (entry) => entry.items.length === 0 || isNoteBest({ on_note: leadsTo(entry) });
/** What the person has said about the meal so far, wherever it is, to be changed: a correction is only about what is different. */
export const wordsAbout = (entry) => noteOnWay(entry)?.text ?? (isWhole(entry) ? entry.analysis?.note : '');
/** What becomes of words on their way, in one line. */
export const noteStatus = ({ problem, isRefused }) => status(isRefused ? 'missing' : 'sending', isRefused ? `Poznámka se nepřidala. ${problem}` : problem ?? 'Přidává se poznámka');

/** `key` is of the job when the server did not have the meal yet, `id` of the entry when it did; it may have got there since. */
async function save({ key, id: known }, note, mode) {
  noteAdded({ key, id: known });
  if (known === null && await noteMeal(key, note)) return true;
  const id = known ?? entryOf(key);
  if (id === null) return false;
  const old = noteOf(id);
  // Another one has another key. The older one goes only when this one is safe.
  await send({ kind: 'note', entry: { id }, note, mode });
  if (old) await discard(old.key);
  return true;
}

/** Asks for the note; `known` is the one that there is, `entry` the meal once it has values. */
export async function askNote({ key = null, id = null, note: known = '', entry = null }) {
  // A day kept by an older version does not say what it leads to: then it only corrects.
  const mode = !entry || isWhole(entry) ? 'estimate' : 'correction';
  const mayAnew = entry !== null && leadsTo(entry) === 'either';
  const effect = entry && effectOf(entry);
  // The same words again are worth sending only when nothing came of them, or when they are to do something else.
  const { state, correction } = entry?.analysis ?? {};
  const isDone = noteOf(id)?.state !== 'refused' && !(state === 'failed' && !correction);
  const text = h('textarea', { id: 'later-note', rows: 2, maxlength: mode === 'correction' ? SENTENCE_CHARS : NOTE_CHARS, enterkeyhint: 'done', autofocus: true, placeholder: 'třeba: je to kuře, bez omáčky', 'aria-label': 'Poznámka' }, known);
  await sheet('Poznámka k\u00a0jídlu', (close, leave) => {
    const submit = async (wanted) => {
      const words = text.value.trim();
      if (!words) {
        text.focus();
        return;
      }
      if ((words !== known || !isDone || wanted !== mode) && !await save({ key, id }, words, wanted)) notice('Tohle jídlo už tu není.');
      close();
    };
    return [
      form({ button: 'Uložit', onsubmit: () => submit(mode) }, text, effect && h('p', { class: 'hint' }, `${effect} ${WAY_BACK}`)),
      mayAnew && form({ button: 'Rozpoznat znovu', quiet: true, onsubmit: () => submit('anew') },
        h('p', { class: 'hint' }, `Rozpoznání znovu začne od začátku ${entry.analysis.photo ? 'z\u00a0fotky a\u00a0poznámky' : 'z\u00a0toho, co napíšeš,'} a\u00a0nahradí i\u00a0tvoje úpravy.`)),
      cancel(leave),
    ].filter(Boolean);
  }, { mayLeave: () => text.value.trim() === known || confirmed('Zahodit poznámku?', 'Jídlo zůstane zapsané bez ní.', 'Zahodit', 'Nechat') });
}

/** Asks for the note of an entry that is shown. */
const askAbout = (entry) => askNote({ id: entry.id, note: wordsAbout(entry) || undefined, entry: entry.items.length > 0 ? entry : null });
/** The way to its note, called by what there is already. */
export const noteButton = (entry, look = {}) => h('button', { type: 'button', 'data-focus': `note-${entry.id}`, onclick: () => askAbout(entry), ...look }, wordsAbout(entry) ? 'Změnit poznámku' : 'Přidat poznámku');

/** The same way among others; `leave` closes them first and says whether it did. */
export const noteWay = (entry, leave) => h('section', { class: 'note-way' },
  h('h3', {}, 'Je to něco jiného?'),
  h('p', { class: 'hint' }, effectOf(entry)),
  noteButton(entry, { class: 'primary', onclick: async () => { if (await leave()) await askAbout(entry); } }));

/**
 * The note on the screen of the meal: what becomes of the one on its way, and
 * the way to write one when it `isOffered`. `retry` asks again with the same
 * one after a failure, null when there is none. Null when there is nothing to show.
 */
export function noteLine(entry, { isOffered, retry }) {
  const note = noteOnWay(entry);
  if (!note && !isOffered) return null;
  return [
    note && h('p', {}, note.text),
    note && noteStatus(note),
    h('p', { class: 'actions' },
      !note && !isWaiting(entry) && h('span', {}, 'Není to ono?'),
      noteButton(entry),
      !note && retry && h('button', { type: 'button', 'data-focus': 'again', onclick: retry }, 'Zkusit znovu'),
      note?.isRefused && h('button', { type: 'button', class: 'link', onclick: () => discard(note.key) }, 'Zahodit')),
  ];
}

/** Takes back the meal of a job. One that has never left the phone can still be brought back. */
export async function undoJob(key, { title, date }) {
  const job = unsent(...MEAL_JOBS).find((one) => one.key === key);
  if (!job) {
    // It has got to the server while the button was being tapped.
    const entry = knownEntry(entryOf(key));
    if (entry) await undoEntry(entry, title);
    return;
  }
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
