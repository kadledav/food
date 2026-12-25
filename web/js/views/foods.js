// Own foods with their values in 100 g.

import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { flagsField } from '../flags.js';
import { choice, field, form } from '../form.js';
import { grams, inHundred, kcal, printed } from '../format.js';
import { valueFields } from '../items.js';
import { meetPerson, onDiet } from '../person.js';
import { goesOver, keepFood } from '../keeping.js';
import { readFoods, removeFood } from '../repertoire.js';
import { Changed, orGone, pick } from '../saved.js';
import { matches } from '../words.js';

/** So many rows are on the screen of a phone with the rest of the page: who sees all of them does not have to look for one. */
const AT_A_GLANCE = 8;

/**
 * Values that the person corrected once, offered at the same thing next time; empty when there are none.
 * `follow(text)` shows those with such a name and returns how many there are; after `changed` it is to be called again.
 */
function rememberedValues(all, changed) {
  const section = h('section', {});
  const forget = async (id) => {
    await api.removeCorrection(id).catch(orGone);
    all = all.filter((one) => one.id !== id);
    changed();
    notice('Už se nenabídne.');
  };
  const follow = (text) => {
    const shown = all.filter(({ name }) => matches(name, text));
    section.hidden = shown.length === 0;
    fill(section,
      h('h2', {}, 'Zapamatované opravy'),
      h('p', { class: 'hint' }, 'Hodnoty na 100 g, jak byly naposledy opravené. U stejné věci se příště nabídnou.'),
      h('ul', { class: 'again-list' }, shown.map(({ id, name, per_100: values }) => h('li', {},
        h('div', { class: 'again' }, h('strong', {}, name), h('small', {}, `${grams(values.fat_high)} tuku, ${kcal(values.kcal)}`)),
        h('button', { type: 'button', class: 'link', 'aria-label': `Zapomenout: ${name}`, onclick: () => forget(id) }, 'Zapomenout')))));
    return shown.length;
  };
  return { element: section, follow };
}

export async function foods() {
  const [all, corrections] = await Promise.all([readFoods(), api.corrections()]);
  const remembered = rememberedValues(corrections, () => draw());
  const list = h('ul', { class: 'again-list' });
  const none = h('p', { class: 'empty' }, 'Zatím žádná. Když vyfotíš obal s tabulkou hodnot, aplikace výrobek nabídne k uložení.');
  const search = h('input', { type: 'search', id: 'food-search', 'aria-label': 'Hledat potravinu', placeholder: 'Hledat potravinu', autocomplete: 'off', enterkeyhint: 'search' });
  /** Always there, else a screen reader would not tell what comes into it. */
  const count = h('p', { class: 'hint', role: 'status' });
  const draw = () => {
    const text = search.value.trim();
    const shown = all.filter(({ name }) => matches(name, text));
    list.hidden = shown.length === 0;
    none.hidden = all.length > 0 || text !== '';
    fill(list, shown.map(({ id, name, per_100: values, unit }) => h('li', {},
      h('a', { class: 'again', href: `#/potraviny/${id}` }, h('strong', {}, name), h('small', {}, `${grams(values.fat_high)} tuku, ${kcal(values.kcal)}${unit === 'ml' ? ` ${inHundred(unit)}` : ''}`)))));
    const found = shown.length + remembered.follow(text);
    count.textContent = text === '' ? '' : found > 0 ? `Nalezeno: ${found}` : 'Nic takového tu není.';
  };
  search.addEventListener('input', draw);
  draw();
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Vlastní potraviny'),
    h('p', { class: 'hint' }, 'Hodnoty na 100 g nebo 100 ml. Nabídnou se, když jídlo skládáš ručně.'),
    all.length + corrections.length > AT_A_GLANCE && [search, count],
    list,
    none,
    h('a', { class: 'button', href: '#/potraviny/nova' }, 'Přidat potravinu'),
    remembered.element,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/znovu' }, 'Zpět')));
}

const MISSING = 'Tahle potravina už neexistuje.';

/** `id` null for a new one. */
export async function food({ id, guard }) {
  await meetPerson();
  const stored = id === null ? null : pick(await readFoods(), id, MISSING);
  const { element, leave } = foodForm({
    heading: stored ? 'Upravit potravinu' : 'Nová potravina', stored, guard, back: '#/potraviny', saved: (go) => go('#/potraviny', 'Uloženo.'),
  });
  const remove = async () => {
    if (!await confirmed('Smazat potravinu?', 'Co je zapsané v jídelníčku, zůstane.', 'Smazat', 'Nechat')) return;
    await removeFood(id);
    leave('#/potraviny', 'Potravina je smazaná.');
  };
  if (stored) element.append(h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat potravinu')));
  return element;
}

/**
 * The form of an own food: `stored` is changed, or a new one is made from
 * `start` {name, per_100, unit, flags} and found by `code`; `doubted` as in
 * `valueFields`, `clash` as in `goesOver`. `save` gets what `keepFood` does, then `saved` gets
 * `leave(address, text)`. `typed` is what `keep` got
 * the last time, when the form was left without an end: then it goes on from
 * there. `keep` gets null when the person throws it away. Without `asksFlags`
 * nothing is asked but what stands on the package. Returns {element, leave}.
 */
export function foodForm({ heading, intro = null, stored = null, start = stored, doubted = {}, code = null, clash = null, guard, back, save = keepFood, saved, typed = null, keep = () => {}, asksFlags = true }) {
  const name = h('input', { id: 'food-name', maxlength: 100, required: true, autocomplete: 'off', value: typed?.name ?? start?.name ?? '' });
  /** What was in the way of the last try. */
  let inTheWay = clash;
  let touched = typed !== null;
  /** Who rewrites the fat, knows it; otherwise the upper estimate stays. */
  let exactFat = typed?.exactFat ?? false;
  const values = valueFields(start?.per_100 ?? {}, (which) => { touched = true; if (which === 'fat') exactFat = true; changed(); }, doubted);
  if (typed) values.retype(typed.values);
  const known = typed ? typed.flags : start?.flags ?? null;
  const flags = asksFlags && (onDiet() || known?.length) ? flagsField(known, { changed: () => changed() }) : null;
  const unit = choice('food-unit', 'Hodnoty jsou', [['g', inHundred('g')], ['ml', inHundred('ml')]], typed?.unit ?? start?.unit ?? 'g', () => changed());
  const state = () => JSON.stringify([flags?.read(), unit.read()]);
  const before = state();
  const isUntouched = () => !touched && state() === before;
  const changed = () => keep(isUntouched() ? null : { name: name.value, values: values.typed(), unit: unit.read(), flags: flags ? flags.read() : known, exactFat });
  name.addEventListener('input', () => { touched = true; changed(); });
  guard(async () => {
    if (isUntouched()) return true;
    const leaves = await confirmed('Odejít bez uložení?', 'Změny ještě nejsou uložené.', 'Odejít', 'Zůstat');
    if (leaves) keep(null);
    return leaves;
  });
  const leave = (address, text) => {
    guard(null);
    location.replace(address);
    notice(text);
  };
  /** Sent without an answer: whether it is there nobody knows. */
  let former = [];
  const submit = async () => {
    const read = values.read(name.value.trim());
    const wanted = { name: name.value.trim(), codes: code ? [code] : [] };
    const over = goesOver(stored, inTheWay, wanted);
    const content = {
      name: wanted.name,
      per_100: { ...read, fat_high: exactFat || !stored ? read.fat : stored.per_100.fat_high },
      flags: flags ? flags.read() : start?.flags ?? null,
      unit: unit.read(),
      ...(code && { codes: [...new Set([...over?.codes ?? [], code])] }),
    };
    try {
      await save({ stored: over, former, content });
    } catch (problem) {
      if (problem instanceof Changed) inTheWay = problem.stored;
      else if (problem.unreachable) former = [...former, content];
      throw problem;
    }
    await saved(leave);
  };
  return {
    leave,
    element: h('section', { class: 'plain-page' },
      h('h1', {}, heading),
      intro,
      form({ button: 'Uložit', onsubmit: submit, back: h('a', { class: 'button', href: back }, 'Zpět') },
        field('Název', name),
        h('section', {}, h('h2', {}, 'Hodnoty'), unit.element, values.element),
        flags && h('section', {}, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element)),
      stored?.codes?.length > 0 && h('p', { class: 'hint' }, `Najde se i čárovým kódem ${stored.codes.map(printed).join(', ')}.`)),
  };
}
