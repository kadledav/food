// What a meal consists of, rewritten by hand: an entry of the diary, a new
// one, or an own meal. All three look the same.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, h, notice } from '../dom.js';
import { flagsField } from '../flags.js';
import { field, form } from '../form.js';
import { now, onDay } from '../format.js';
import { itemsField } from '../items.js';
import { newKey } from '../key.js';
import { meetPerson, onDiet } from '../person.js';
import { loadRepertoire, offers, ownMeal } from '../repertoire.js';
import { whenChoice } from '../when.js';

/**
 * `food` is {title, flags, items}, `save` gets the new one and resolves to the
 * address where to go. `more` are fields between the name and the items.
 */
function editor({ heading, food, more = null, end = null, back, save, guard }) {
  const title = h('input', { id: 'meal-title', maxlength: 100, autocomplete: 'off', value: food.title, placeholder: 'podle první položky' });
  const flags = onDiet() || food.flags?.length ? flagsField(food.flags) : null;
  const items = itemsField(food.items, { offers, added: (item) => flags?.add(item.flags) });
  const state = () => JSON.stringify([title.value.trim(), flags?.read()]);
  const before = state();
  guard(async () => (!items.changed() && state() === before)
    || confirmed('Odejít bez uložení?', 'Změny ještě nejsou uložené.', 'Odejít', 'Zůstat'));
  const element = form({ button: 'Uložit', busy: 'Ukládám…', back: h('a', { class: 'button', href: back }, 'Zpět'), onsubmit: async () => {
    const consists = items.read();
    const address = await save({ title: title.value.trim() || items.names()[0], flags: flags ? flags.read() : food.flags, items: consists });
    guard(null);
    location.replace(address);
  } },
  field('Název jídla', title),
  more,
  h('section', {}, h('h2', {}, 'Z čeho se skládá'), items.element),
  flags && h('section', {}, h('h2', {}, 'Je v tom něco z tohohle?'), flags.element));
  element.classList.add('editor');
  return {
    choose: items.choose,
    element: h('section', { class: 'plain-page' }, h('h1', {}, heading), element, end),
  };
}

/** What can be added is only a help: without a signal the last known is offered. */
const prepare = () => Promise.all([meetPerson(), loadRepertoire()]).catch((problem) => {
  if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
});

export async function editEntry({ date, id, session, guard }) {
  const find = (day) => day?.entries.find((one) => one.id === id);
  let shown = find(diary.knownDay(date)) ?? find(await diary.loadDay(date, session().today));
  if (!shown) throw new api.ApiError('Tenhle záznam už neexistuje.', 404);
  await prepare();
  const address = `#/zaznam/${date}/${id}`;
  return editor({
    heading: shown.items.length > 0 ? 'Upravit jídlo' : 'Zapsat hodnoty ručně',
    food: { ...shown, title: shown.title || shown.analysis?.note?.slice(0, 100) || '' },
    back: address,
    guard,
    save: async (food) => {
      const { revision, time, meal } = shown;
      try {
        await diary.change(() => api.changeEntry(id, { revision, date, time, meal, ...food }));
      } catch (problem) {
        if (!(problem instanceof api.Conflict)) throw problem;
        shown = await api.entry(id);
        throw new api.ApiError('Záznam se mezitím změnil. Když teď uložíš znovu, bude platit tvoje verze.', 409);
      }
      return address;
    },
  }).element;
}

/** A meal written by hand, without the model. */
export async function newEntry({ date, guard }) {
  await prepare();
  const when = whenChoice(date === now().date ? now() : { date });
  const key = newKey();
  const { element, choose } = editor({
    heading: 'Zapsat ručně',
    food: { title: '', flags: null, items: [] },
    more: when.element,
    back: dayAddress(date),
    guard,
    save: async (food) => {
      const entry = await api.addEntry({ key, ...when.read(), ...food });
      diary.add(entry);
      notice(`Zapsáno ${onDay(entry.date, now().date)}.`);
      return dayAddress(entry.date);
    },
  });
  // There is nothing to look at before the first food.
  setTimeout(choose);
  return element;
}

export async function editMeal({ id, guard }) {
  await prepare();
  const meal = ownMeal(id);
  if (!meal) throw new api.ApiError('Tohle jídlo už mezi tvými není.', 404);
  const remove = async () => {
    if (!await confirmed('Smazat z mých jídel?', 'Co je zapsané v jídelníčku, zůstane.', 'Smazat', 'Nechat')) return;
    await api.removeMeal(id);
    guard(null);
    location.replace('#/znovu');
    notice('Jídlo je smazané.');
  };
  return editor({
    heading: 'Moje jídlo',
    food: meal,
    back: '#/znovu',
    guard,
    end: h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat z mých jídel')),
    save: async (food) => {
      await api.changeMeal(id, { revision: meal.revision, ...food });
      return '#/znovu';
    },
  }).element;
}
