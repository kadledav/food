// "Zkusit přesněji": asks the model about the same thing once more, with the
// note changed if need be.

import { ApiError } from './api.js';
import { fill, h } from './dom.js';
import { field, form, tooLong } from './form.js';

/**
 * `send` gets {precise, note}, without the note when it did not change.
 * Returns {element, update}: `update` takes the present analysis, or null
 * when it cannot be repeated now. `title` and `hint` are for one that has an
 * answer already, `label` and `longest` for the note. `isThorough()` tells whether
 * the new analysis really is a better one: only then may `hint` promise it, else `plainHint` is said.
 */
export function repeating(send, { title = 'Nesedí to?', hint = 'Důkladnější rozbor nahradí současné hodnoty.', plainHint = 'Nový rozbor nahradí současné hodnoty, přesnější být nemusí.', isThorough = () => true, label = 'Poznámka pro rozbor', longest = 500 } = {}) {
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
    const note = h('textarea', { id: 'again-note', rows: 2, enterkeyhint: 'done' });
    note.value = analysis.note ?? '';
    const submit = () => {
      const text = note.value.trim();
      if (tooLong(text, longest)) throw new ApiError(tooLong(text, longest), 422);
      return send({ precise: !failed || analysis.precise, ...(text !== (analysis.note ?? '') && { note: text }) });
    };
    fill(element, h('section', {},
      h('h2', {}, failed ? 'Zkusit to znovu' : title),
      form({ button: failed ? 'Zkusit znovu' : 'Zkusit přesněji', onsubmit: submit, quiet: !failed },
        field(label, note, failed ? null : isThorough() ? hint : plainHint))));
  };
  return { element, update };
}
