// "Opravit větou": one sentence says what is different, the model changes only
// that. The sentence waits in the queue and is never lost.

import { isWaiting } from '../diary.js';
import { fill, h, notice } from '../dom.js';
import { field, form } from '../form.js';
import { kcal } from '../format.js';
import { fatRange, status } from '../parts.js';
import { discard, send, tryAgain, unsent } from '../queue.js';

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

/** What the last correction changed, with the way back; null when there is none to take back. */
export function corrected(entry, limits, undo) {
  const before = entry.before_correction;
  if (!before || isWaiting(entry)) return null;
  const sentence = correctionState(entry) === 'done' ? `Opraveno: ${entry.analysis.correction}` : 'Opraveno podle tvé věty';
  return h('div', { class: 'written' },
    h('p', {}, h('span', {}, h('strong', {}, sentence), h('small', {}, `Předtím ${fatRange(before.totals, limits)} tuku, ${kcal(before.totals.kcal)}`))),
    h('span', { class: 'written-actions' }, h('button', { type: 'button', class: 'link', 'data-focus': 'undo-correction', onclick: undo }, 'Vrátit')));
}

/**
 * Returns {element, update}: `update` takes the entry, or null when it cannot
 * be corrected now. `sent` is called once the sentence is on its way,
 * `refused` when the server did not take it: the entry may be another one now.
 */
export function correcting({ sent, refused }) {
  const element = h('div', {});
  let drawn = null;
  /** The entry as it is shown now: the sentence is about this one. */
  let shown = null;

  const onWay = ({ key, sentence, state, slow, problem }) => h('section', {},
    h('h2', {}, 'Oprava'),
    h('p', {}, sentence),
    status('sending', problem ?? (state !== 'sending' ? 'Čeká na odeslání' : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se')),
    (problem || slow || state !== 'sending') && h('div', { class: 'actions' },
      (problem || slow) && h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Odeslat teď'),
      h('button', { type: 'button', class: 'link', onclick: () => discard(key) }, 'Zrušit opravu')));

  /** `last` is the job that the server did not take, if any. */
  const writing = (last, sentence) => {
    const text = h('textarea', { id: 'correction', rows: 2, maxlength: SENTENCE_CHARS, enterkeyhint: 'done', required: true, placeholder: 'třeba: bylo to na másle' }, sentence);
    const submit = async () => {
      const words = text.value.trim();
      if (!words) {
        text.focus();
        return;
      }
      const { id, revision, analysis } = shown;
      // In the place of the refused one, so that there is always just one sentence.
      const { safe } = await send({ kind: 'correct', entry: { id, revision, correction: analysis?.correction ?? null }, sentence: words }, last && { key: last.key });
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se oprava odešle.');
      sent();
    };
    return h('section', {},
      h('h2', {}, 'Bylo to jinak?'),
      last && status('missing', last.problem),
      form({ button: 'Opravit větou', onsubmit: submit, quiet: true }, field('Napiš, co je jinak', text, 'Zbytek zůstane. Opravu jde vzít zpátky.')));
  };

  /** Drawn only when the state changes, so that it does not take a half-written sentence away. */
  const update = (entry) => {
    const job = entry && correctionOf(entry);
    const failed = entry && correctionState(entry) === 'failed' ? entry.analysis.correction : '';
    const sentence = job?.sentence ?? failed;
    const state = entry && JSON.stringify([entry.id, sentence, job && [job.key, job.state, job.problem, job.slow]]);
    shown = entry;
    if (drawn === state) return;
    drawn = state;
    fill(element, entry && (job && job.state !== 'refused' ? onWay(job) : writing(job, sentence)));
    if (job?.state === 'refused') refused();
  };
  return { element, update };
}
