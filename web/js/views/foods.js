// Own foods with their values in 100 g.

import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { flagsField } from '../flags.js';
import { field, form } from '../form.js';
import { grams, kcal } from '../format.js';
import { valueFields } from '../items.js';
import { meetPerson, onDiet } from '../person.js';
import { Changed, holds, orGone, pick, saveOver } from '../saved.js';

/** Values that the person corrected once, offered at the same thing next time; empty when there are none. */
function rememberedValues(all) {
  const section = h('section', {});
  const forget = async (id) => {
    await api.removeCorrection(id).catch(orGone);
    all = all.filter((one) => one.id !== id);
    draw();
    notice('Už se nenabídne.');
  };
  const draw = () => {
    section.hidden = all.length === 0;
    fill(section,
      h('h2', {}, 'Zapamatované opravy'),
      h('p', { class: 'hint' }, 'Hodnoty na 100 g, jak byly naposledy opravené. U stejné věci se příště nabídnou.'),
      h('ul', { class: 'again-list' }, all.map(({ id, name, per_100: values }) => h('li', {},
        h('div', { class: 'again' }, h('strong', {}, name), h('small', {}, `${grams(values.fat_high)} tuku, ${kcal(values.kcal)}`)),
        h('button', { type: 'button', class: 'link', 'aria-label': `Zapomenout: ${name}`, onclick: () => forget(id) }, 'Zapomenout')))));
  };
  draw();
  return section;
}

export async function foods() {
  const [all, corrections] = await Promise.all([api.foods(), api.corrections()]);
  return h('section', { class: 'plain-page' },
    h('h1', {}, 'Vlastní potraviny'),
    h('p', { class: 'hint' }, 'Hodnoty na 100 g. Nabídnou se, když jídlo skládáš ručně.'),
    all.length > 0
      ? h('ul', { class: 'again-list' }, all.map(({ id, name, per_100: values }) => h('li', {},
        h('a', { class: 'again', href: `#/potraviny/${id}` }, h('strong', {}, name), h('small', {}, `${grams(values.fat_high)} tuku, ${kcal(values.kcal)}`)))))
      : h('p', { class: 'empty' }, 'Zatím žádná. Když vyfotíš obal s tabulkou hodnot, aplikace výrobek nabídne k uložení.'),
    h('a', { class: 'button', href: '#/potraviny/nova' }, 'Přidat potravinu'),
    rememberedValues(corrections),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/znovu' }, 'Zpět')));
}

/** `id` null for a new one. */
export async function food({ id, guard }) {
  await meetPerson();
  const missing = 'Tahle potravina už neexistuje.';
  const stored = id === null ? null : pick(await api.foods(), id, missing);
  const name = h('input', { id: 'food-name', maxlength: 100, required: true, autocomplete: 'off', value: stored?.name ?? '' });
  /** Over which state it is saved, null while there is none. */
  let latest = stored;
  let touched = false;
  /** Who rewrites the fat, knows it; otherwise the upper estimate stays. */
  let exactFat = false;
  const values = valueFields(stored?.per_100 ?? {}, (which) => { touched = true; if (which === 'fat') exactFat = true; });
  const flags = onDiet() || stored?.flags?.length ? flagsField(stored?.flags ?? null) : null;
  const before = JSON.stringify(flags?.read());
  name.addEventListener('input', () => { touched = true; });
  guard(async () => (!touched && JSON.stringify(flags?.read()) === before)
    || confirmed('Odejít bez uložení?', 'Změny ještě nejsou uložené.', 'Odejít', 'Zůstat'));
  const leave = (text) => {
    guard(null);
    location.replace('#/potraviny');
    notice(text);
  };
  const change = async ({ id: which, revision }, content) => {
    try {
      await saveOver({
        revision,
        sent: content,
        save: () => api.changeFood(which, { revision, ...content }),
        load: async () => pick(await api.foods(), which, missing),
      });
    } catch (problem) {
      if (problem instanceof Changed) latest = problem.stored;
      throw problem;
    }
  };
  /** What was sent and whether it arrived nobody knows. A food has no key to tell. */
  let unsure = null;
  const add = async (content) => {
    const find = async (what) => (await api.foods()).find((one) => holds(one, what)) ?? null;
    if (unsure) latest = await find(unsure);
    unsure = null;
    if (latest) return change(latest, content);
    try {
      return await api.addFood(content);
    } catch (problem) {
      if (problem.unreachable) unsure = content;
      // Sent before this page was loaded again.
      if (problem instanceof api.Conflict && await find(content)) return undefined;
      throw problem;
    }
  };
  const save = async () => {
    const read = values.read(name.value.trim());
    const content = {
      name: name.value.trim(),
      per_100: { ...read, fat_high: exactFat || !stored ? read.fat : stored.per_100.fat_high },
      flags: flags ? flags.read() : stored?.flags ?? null,
    };
    await (latest ? change(latest, content) : add(content));
    leave('Uloženo.');
  };
  const remove = async () => {
    if (!await confirmed('Smazat potravinu?', 'Co je zapsané v jídelníčku, zůstane.', 'Smazat', 'Nechat')) return;
    await api.removeFood(id).catch(orGone);
    leave('Potravina je smazaná.');
  };
  return h('section', { class: 'plain-page' },
    h('h1', {}, stored ? 'Upravit potravinu' : 'Nová potravina'),
    form({ button: 'Uložit', onsubmit: save, back: h('a', { class: 'button', href: '#/potraviny' }, 'Zpět') },
      field('Název', name),
      h('section', {}, h('h2', {}, 'Ve 100 g'), values.element),
      flags && h('section', {}, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element)),
    stored && h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat potravinu')));
}
