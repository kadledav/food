// Which model works for an account: the presets, and an own choice for each
// kind of work.

import { fill, h } from './dom.js';
import { choice } from './form.js';
import { cents } from './format.js';

const PRESETS = [['cheapest', 'Nejlevnější'], ['cheap', 'Levný'], ['own', 'Vlastní']];
/** What the presets are called. */
export const presetName = (preset) => PRESETS.find(([key]) => key === preset)[1];

const WORK = [['meal', 'Jídlo z\u00a0fotky nebo textu'], ['label', 'Obal'], ['dishes', 'Jídelní lístek'], ['recipe', 'Recept'], ['precise', 'Zkusit přesněji']];
const EFFORTS = { low: 'malé úsilí', medium: 'střední úsilí', high: 'velké úsilí' };

/** "claude-haiku-5-5" is Haiku 5.5. */
const modelName = (model) => {
  const [name, ...version] = model.replace(/^claude-/, '').split('-');
  return [name[0].toUpperCase() + name.slice(1), version.join('.')].filter(Boolean).join('\u00a0');
};
const costOf = (cost) => (cost === null ? 'cena neznámá' : `asi ${cents(cost)}`);

/** Two selects for one kind of work. */
function workerPart([work, title], { models, efforts }, { model, effort }) {
  const which = h('select', { 'aria-label': `${title}: model` }, models.map((one) => h('option', { value: one.model }, `${modelName(one.model)}, ${costOf(one.cost)}`)));
  const how = h('select', { 'aria-label': `${title}: úsilí` }, efforts.map((one) => h('option', { value: one }, EFFORTS[one])));
  which.value = model;
  how.value = effort;
  // The server may have a usual model that is not among those to choose from.
  if (which.selectedIndex < 0) which.selectedIndex = 0;
  return {
    element: h('fieldset', { class: 'worker' }, h('legend', {}, title), which, how),
    read: () => [work, { model: which.value, effort: how.value }],
  };
}

/**
 * The choice as the server describes it. Returns {element, read}; what is not
 * from a preset is unfolded only when somebody wants it.
 */
export function modelsPart(known) {
  const { setting, usual, precise } = known;
  const startOf = (work) => (setting.preset === 'own' ? setting[work] : work === 'precise' ? precise : usual);
  const workers = WORK.map((one) => workerPart(one, known, startOf(one[0])));
  const about = h('div', { class: 'about-models' });
  const words = {
    cheapest: () => h('p', { class: 'hint' }, `Všechno počítá ${modelName(usual.model)}, i\u00a0„Zkusit přesněji“. Rozbor stojí ${costOf(usual.cost)}.`),
    cheap: () => h('p', { class: 'hint' }, `Počítá ${modelName(usual.model)}, rozbor stojí ${costOf(usual.cost)}. „Zkusit přesněji“ počítá ${modelName(precise.model)}, to stojí ${costOf(precise.cost)}.`),
    own: () => [
      h('p', { class: 'hint' }, 'Silnější model stojí nejméně desetkrát víc a\u00a0lepší odhad nezaručuje. Ceny jsou odhad pro fotku běžného jídla, větší úsilí stojí víc.'),
      workers.map(({ element }) => element),
    ],
  };
  const which = choice('preset', 'Kdo počítá', PRESETS, setting.preset, () => draw());
  const draw = () => fill(about, words[which.read()]());
  draw();
  return {
    element: [which.element, about],
    read: () => {
      const preset = which.read();
      return preset === 'own' ? { preset, ...Object.fromEntries(workers.map(({ read }) => read())) } : { preset };
    },
  };
}
