// "Opravit větou": one sentence says what is different, the model changes only
// that. The sentence waits in the queue and is never lost.

import { isWaiting } from '../diary.js';
import { fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { brief, kcal } from '../format.js';
import { mostFat, status } from '../parts.js';
import { discard, send, tryAgain, unsent } from '../queue.js';

/** So long after it was cancelled a correction may still come to the server. */
const LATE_MS = 2 * 60_000;
/** Those that were cancelled when they could be on their way: {revision, sentence, at} by the entry. */
const cancelled = new Map();
async function cancel({ key, tried, entry: { id, revision }, sentence }) {
  if (tried) cancelled.set(id, { revision, sentence, at: Date.now() });
  await discard(key);
}
/** Was the last correction used although it was cancelled? */
export function cameLate({ id, revision, analysis }) {
  const one = cancelled.get(id);
  return one !== undefined && revision !== one.revision && analysis?.correction === one.sentence;
}
/** May a cancelled one still come, so that the entry is worth watching? */
export const mayCome = (entry) => cancelled.has(entry.id) && !cameLate(entry) && Date.now() - cancelled.get(entry.id).at < LATE_MS;
export const LATE = 'Oprava už byla na cestě, takže se použila.';

const SENTENCE_CHARS = 200;

const correctionOf = ({ id }) => unsent('correct').find(({ entry }) => entry.id === id);

/** What came of the last run, when it was a correction; else null. */
export const correctionState = ({ analysis }) => (analysis?.correction ? analysis.state : null);

/** One line for the day about a correction that has not left this phone, or null. */
export function correctionOnWay(entry) {
  const job = correctionOf(entry);
  if (!job) return null;
  return job.state === 'refused' ? 'Oprava se neodeslala, otevři jídlo' : 'Oprava čeká na odeslání';
}

/** With the entry goes the sentence about it. */
export const forgetCorrection = async (entry) => {
  const job = correctionOf(entry);
  if (job) await discard(job.key);
};

/** What was done with the meal, in words that hold whatever has failed since. */
function doneWords({ before_correction: { anew }, analysis }) {
  const isLast = analysis?.state === 'done';
  if (!anew) return isLast && analysis.correction ? `Opraveno: ${analysis.correction}` : 'Opraveno podle tvé věty';
  if (!isLast || !analysis.note) return 'Rozpoznáno znovu';
  return `Rozpoznáno znovu ${analysis.photo ? 's\u00a0poznámkou' : 'z\u00a0popisu'}: ${brief(analysis.note)}`;
}

/** What the last correction or new estimate changed, with the way back; null when there is none to take back. */
export function corrected(entry, limits, undo) {
  const before = entry.before_correction;
  if (!before || isWaiting(entry)) return null;
  return h('div', { class: 'written' },
    h('p', {}, h('span', {}, h('strong', {}, doneWords(entry)), cameLate(entry) && h('small', {}, LATE), h('small', {}, `Předtím ${mostFat(before.totals, limits?.meal)} tuku, ${kcal(before.totals.kcal)}`))),
    h('span', { class: 'written-actions' }, h('button', { type: 'button', class: 'link', 'data-focus': 'undo-correction', onclick: undo }, 'Vrátit')));
}

/**
 * Returns {element, update, writing}: `element` says what becomes of a sentence
 * on its way, `update` takes the entry, or null when it cannot be corrected now,
 * `writing` makes the form. `stopped` is called when a sentence was cancelled,
 * `refused` when the server did not take it: the entry may be another one now,
 * and `again` when it is to be written anew. `present()` returns the entry of now and throws when another one is drawn.
 */
export function correcting({ present, stopped, refused, again }) {
  const element = h('div', {});
  let drawn = null;
  /** The entry as it is shown now: the sentence is about this one. */
  let shown = null;

  const onWay = ({ sentence, state, slow, problem, ...job }) => h('section', {},
    h('h2', {}, 'Oprava'),
    h('p', {}, sentence),
    status('sending', problem ?? (state !== 'sending' ? 'Čeká na odeslání' : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se')),
    (problem || slow || state !== 'sending') && h('div', { class: 'actions' },
      (problem || slow) && h('button', { type: 'button', onclick: () => tryAgain(job.key) }, 'Odeslat teď'),
      h('button', { type: 'button', class: 'link', onclick: async () => { await cancel({ sentence, ...job }); stopped(); } }, 'Zrušit opravu')));

  /** The sentence that did not work out, to be put right. */
  const triedBefore = () => correctionOf(shown)?.sentence ?? (correctionState(shown) === 'failed' ? shown.analysis.correction : '');
  /**
   * The form for the sentence, `done` is called once it is handed over. It
   * `isAside` where another way comes first. Returns {element, isWritten}.
   */
  const writing = (done, { isAside }) => {
    // The job that the server did not take, if any.
    const last = correctionOf(shown);
    const before = triedBefore();
    const text = h('textarea', { id: 'correction', rows: 2, maxlength: SENTENCE_CHARS, enterkeyhint: 'done', required: true, placeholder: 'třeba: bylo to na másle' }, before);
    const submit = async () => {
      const words = text.value.trim();
      if (!words) {
        text.focus();
        return;
      }
      const { id, revision, analysis } = present();
      cancelled.delete(id);
      // In the place of the refused one, so that there is always just one sentence.
      const { safe } = await send({ kind: 'correct', entry: { id, revision, correction: analysis?.correction ?? null }, sentence: words }, last && { key: last.key });
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se oprava odešle.');
      done();
    };
    return {
      element: h('section', {}, last && status('missing', last.problem),
        form({ button: 'Opravit větou', onsubmit: submit, quiet: isAside }, field(isAside ? 'Drobná změna? Napiš, co je jinak' : 'Napiš, co je jinak', text, `${isAside ? 'Jídlo zůstane, změní se jen to, co napíšeš.' : 'Zbytek zůstane.'} Opravu jde vzít zpátky.`))),
      isWritten: () => text.value.trim() !== before,
    };
  };

  const update = (entry) => {
    const job = entry && correctionOf(entry);
    const state = entry && JSON.stringify([entry.id, job && [job.key, job.sentence, job.state, job.problem, job.slow]]);
    shown = entry;
    if (drawn === state) return;
    drawn = state;
    fill(element, job && (job.state === 'refused' ? h('section', {}, h('h2', {}, 'Oprava'), h('p', {}, job.sentence), status('missing', job.problem),
      h('div', { class: 'actions' }, h('button', { type: 'button', onclick: again }, 'Opravit znovu'), h('button', { type: 'button', class: 'link', onclick: () => discard(job.key) }, 'Zahodit'))) : onWay(job)));
    if (job?.state === 'refused') refused();
  };
  return { element, update, writing };
}
