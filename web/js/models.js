// Which model works for an account: the presets, and an own choice for each
// kind of work.

import { fill, h } from './dom.js';
import { choice } from './form.js';
import { cents } from './format.js';

const PRESETS = [['cheapest', 'Nejlevnější'], ['cheap', 'Levný'], ['own', 'Vlastní']];
/** What the presets are called. */
export const presetName = (preset) => PRESETS.find(([key]) => key === preset)[1];
/** What one means for whoever has it and never saw the others; `thorough` is what "Zkusit přesněji" means for a meal. */
export const presetWords = (preset, thorough) => {
  if (preset === 'own') return 'Modely vybral správce zvlášť pro každý druh rozboru.';
  if (preset === 'cheapest') return 'Všechno počítá stejný model, i „Zkusit přesněji“.';
  return thorough === 'model' ? 'Všechno počítá levný model, jen „Zkusit přesněji“ silnější.' : null;
};

const WORK = [['meal', 'Jídlo z\u00a0fotky nebo textu'], ['label', 'Obal'], ['dishes', 'Můžu tohle? a\u00a0jídelní lístek'], ['recipe', 'Recept'], ['precise', 'Zkusit přesněji']];
const EFFORTS = { low: 'malé úsilí', medium: 'střední úsilí', high: 'velké úsilí' };

/** "claude-haiku-5-5" is Haiku 5.5. */
const modelName = (model) => {
  const [name, ...version] = model.replace(/^claude-/, '').split('-');
  return [name[0].toUpperCase() + name.slice(1), version.join('.')].filter(Boolean).join('\u00a0');
};
const costOf = (cost) => (cost === null ? 'cena neznámá' : `asi ${cents(cost)}`);

/** Two selects for one kind of work; `cheap` is what "Levný" costs there. */
function workerPart([work, title], { models, efforts }, { model, effort }, cheap) {
  const about = h('p', { class: 'worker-cost', id: `cost-of-${work}` });
  // A small screen with large text cuts the selects off, so it is said below too.
  const tell = () => {
    const { costs } = models.find((one) => one.model === which.value);
    const cost = costs[how.value];
    // The price of each model is for the effort that is chosen beside it.
    models.forEach((one, index) => { which.options[index].textContent = `${modelName(one.model)}, ${costOf(one.costs[how.value])}`; });
    const times = cheap > 0 ? Math.round(cost / cheap) : 1;
    fill(about, `${modelName(which.value)}, ${EFFORTS[how.value]}: `, h('strong', {}, `${costOf(cost)} za\u00a0fotku`),
      times > 1 && `, ${times}krát víc než „Levný“`, '.');
  };
  const which = h('select', { 'aria-label': `${title}: model`, 'aria-describedby': about.id, onchange: tell }, models.map((one) => h('option', { value: one.model }, modelName(one.model))));
  const how = h('select', { 'aria-label': `${title}: úsilí`, 'aria-describedby': about.id, onchange: tell }, efforts.map((one) => h('option', { value: one }, EFFORTS[one])));
  which.value = model;
  how.value = effort;
  // The server may have a usual model that is not among those to choose from.
  if (which.selectedIndex < 0) which.selectedIndex = 0;
  tell();
  return {
    element: h('fieldset', { class: 'worker' }, h('legend', {}, title), which, how, about),
    read: () => [work, { model: which.value, effort: how.value }],
  };
}

/**
 * The choice as the server describes it. Returns {element, read}; what is not
 * from a preset is unfolded only when somebody wants it.
 */
export function modelsPart(known) {
  const { setting, usual, precise } = known;
  const workers = WORK.map((one) => {
    const [work] = one;
    const cheap = work === 'precise' ? precise : usual;
    return workerPart(one, known, setting.preset === 'own' ? setting[work] : cheap, cheap.cost);
  });
  const about = h('div', { class: 'about-models' });
  // By the prices of now: the usual model may be another one than a Haiku.
  const others = known.models.filter(({ model }) => model !== usual.model).map(({ costs }) => Math.min(...Object.values(costs)));
  const dearer = others.filter((cost) => usual.cost > 0 && cost > usual.cost);
  const times = Math.floor(Math.min(...dearer) / usual.cost);
  const words = {
    cheapest: () => h('p', { class: 'hint' }, `Všechno počítá ${modelName(usual.model)}, i\u00a0„Zkusit přesněji“. Rozbor stojí ${costOf(usual.cost)}.`),
    cheap: () => h('p', { class: 'hint' }, `Počítá ${modelName(usual.model)}, rozbor stojí ${costOf(usual.cost)}. „Zkusit přesněji“ počítá ${modelName(precise.model)}, to stojí ${costOf(precise.cost)}.`),
    own: () => [
      h('p', { class: 'hint' }, `Silnější model ${dearer.length > 0 && times > 1 ? `stojí nejméně ${times}krát víc a\u00a0` : ''}lepší odhad nezaručuje. Ceny jsou odhad pro fotku běžného jídla, větší úsilí stojí víc.`),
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
