// "Zkusit přesněji": asks the model about the same thing once more, with the
// note changed if need be.

import { fill, h } from './dom.js';
import { field, form } from './form.js';

/**
 * `send` gets {precise, note}, without the note when it did not change.
 * Returns {element, update}: `update` takes the present analysis, or null
 * when it cannot be repeated now.
 */
export function repeating(send) {
  const element = h('div', {});
  let drawn = null;

  /** Drawn only when the state changes, so that it does not take a half-written note away. */
  const update = (analysis) => {
    const state = analysis && `${analysis.state} ${analysis.note}`;
    if (drawn === state) return;
    drawn = state;
    if (!analysis) {
      fill(element);
      return;
    }
    const failed = analysis.state === 'failed';
    const note = h('textarea', { id: 'again-note', rows: 2, maxlength: 500, enterkeyhint: 'done' });
    note.value = analysis.note ?? '';
    const submit = () => {
      const text = note.value.trim();
      return send({ precise: !failed || analysis.precise, ...(text !== (analysis.note ?? '') && { note: text }) });
    };
    fill(element, h('section', {},
      h('h2', {}, failed ? 'Zkusit to znovu' : 'Nesedí to?'),
      form({ button: failed ? 'Zkusit znovu' : 'Zkusit přesněji', onsubmit: submit, quiet: !failed },
        field('Poznámka pro rozbor', note, failed ? null : 'Důkladnější rozbor nahradí současné hodnoty.'))));
  };
  return { element, update };
}
