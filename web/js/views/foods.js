// Own foods with their values in 100 g.

import * as api from '../api.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { flagsField } from '../flags.js';
import { field, form } from '../form.js';
import { grams, kcal } from '../format.js';
import { valueFields } from '../items.js';
import { meetPerson, onDiet } from '../person.js';

/** Values that the person corrected once, offered at the same thing next time; empty when there are none. */
function rememberedValues(all) {
  const section = h('section', {});
  const forget = async (id) => {
    await api.removeCorrection(id);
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
  const stored = id === null ? null : (await api.foods()).find((one) => one.id === id);
  if (stored === undefined) throw new api.ApiError('Tahle potravina už neexistuje.', 404);
  const name = h('input', { id: 'food-name', maxlength: 100, required: true, autocomplete: 'off', value: stored?.name ?? '' });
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
  const save = async () => {
    const read = values.read(name.value.trim());
    const content = {
      name: name.value.trim(),
      per_100: { ...read, fat_high: exactFat || !stored ? read.fat : stored.per_100.fat_high },
      flags: flags ? flags.read() : stored?.flags ?? null,
    };
    await (stored ? api.changeFood(id, { revision: stored.revision, ...content }) : api.addFood(content));
    leave('Uloženo.');
  };
  const remove = async () => {
    if (!await confirmed('Smazat potravinu?', 'Co je zapsané v jídelníčku, zůstane.', 'Smazat', 'Nechat')) return;
    await api.removeFood(id);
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
