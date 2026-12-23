// One meal: what the model found in it and the few things to change.

import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, notice, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { clock, dayName, grams, kcal, mealName, range } from '../format.js';
import { balance, butter, status, title } from '../parts.js';
import { PORTIONS, portionOf, rememberPortion, scaled } from '../portion.js';
import { refreshing } from '../refresh.js';
import { fitting, fullVerdict } from '../verdict.js';
import { whenFields } from '../when.js';

export async function entry({ date, id, session, signal }) {
  const { today, analyses } = session();
  const find = (day) => day?.entries.find((one) => one.id === id);
  let day = diary.knownDay(date);
  if (!find(day)) day = await diary.loadDay(date, today);
  let shown = find(day);
  if (!shown) throw new api.ApiError('Tenhle záznam už neexistuje.', 404);

  const photo = h('div', { class: 'entry-photo' });
  const top = h('div', {});
  const question = h('div', {});
  const portions = h('div', {});
  const effect = h('div', {});
  const contents = h('div', {});
  const again = h('div', {});
  const element = h('article', { class: 'entry' }, photo, top, question, portions, effect, contents, again,
    h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: () => remove() }, 'Smazat záznam')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: date === today ? '#/' : `#/den/${date}` }, date === today ? 'Zpět na dnešek' : 'Zpět na den')));

  let busy = false;
  /** Runs a change that answers with the new entry, then shows its day. */
  const change = async (work) => {
    // Two changes at once would only refuse each other.
    if (busy) return;
    busy = true;
    element.setAttribute('aria-busy', 'true');
    let fresh;
    try {
      fresh = await diary.change(work);
    } catch (problem) {
      if (!(problem instanceof api.Conflict)) throw problem;
      await refresh();
      throw new api.ApiError('Záznam se mezitím změnil. Teď je tu nový stav, zkus to znovu.', problem.status);
    } finally {
      busy = false;
      element.removeAttribute('aria-busy');
    }
    if (fresh.date !== date) {
      location.replace(`#/zaznam/${fresh.date}/${id}`);
      return;
    }
    shown = fresh;
    draw();
    await refresh();
  };

  const pick = (factor) => change(async () => {
    const { items } = portionOf(shown);
    const { revision, time, meal, title: name, flags } = shown;
    const fresh = await api.changeEntry(id, { revision, date, time, meal, title: name, flags, items: scaled(items, factor) });
    rememberPortion(fresh, { factor, items });
    return fresh;
  });

  /** A change that leaves the food as it is. */
  const keepingFood = (work) => change(async () => {
    const portion = portionOf(shown);
    const fresh = await work();
    rememberPortion(fresh, portion);
    return fresh;
  });

  const move = () => sheet('Kdy to bylo', (close) => {
    const when = whenFields(shown);
    return [
      form({ button: 'Uložit', onsubmit: async () => {
        const { revision, title: name, flags, items } = shown;
        await keepingFood(() => api.changeEntry(id, { revision, title: name, flags, items, ...when.read() }));
        close();
      } }, when.element),
      h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
    ];
  });

  const remove = async () => {
    if (!await confirmed('Smazat záznam?', `${title(shown)} zmizí z jídelníčku i s fotkou. Vrátit to nejde.`, 'Smazat', 'Nechat')) return;
    await diary.change(() => api.removeEntry(id));
    location.hash = date === today ? '#/' : `#/den/${date}`;
    notice('Záznam je smazaný.');
  };

  const analyse = (request) => change(() => api.analyseAgain(id, { revision: shown.revision, ...request }));

  const drawTop = () => {
    const { analysis } = shown;
    const known = shown.items.length > 0;
    fill(top,
      h('h1', {}, title(shown)),
      h('p', { class: 'entry-when' },
        h('span', {}, `${mealName(shown.meal)}, ${dayName(date, today).toLowerCase()} ${clock(shown.time)}`),
        h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: move }, 'Změnit')),
      diary.isWaiting(shown) && status('waiting', known ? 'Počítá se znovu, zatím platí původní hodnoty.' : 'Čeká se na hodnoty. Můžeš to zavřít, doplní se samy.'),
      analysis?.state === 'failed' && status('missing', `${known ? 'Nový rozbor se nepovedl, platí původní hodnoty.' : 'Bez hodnot.'} ${analysis.failure.message}`),
      shown.verdict && fullVerdict(shown));
    fill(effect, known && day.diet && impact());
  };

  const fatOf = ({ fat, fat_high: high }) => range(fat, high, day.diet?.limits.meal);

  /** What this meal did to the day. */
  const impact = () => {
    const { over, amount, text } = balance(day.diet);
    const incomplete = diary.missing(day) > 0;
    const rest = over
      ? `${date === today ? 'dnes jsi' : 'ten den je to'} ${text} přes limit`
      : `${date === today ? 'pak dnes zbývá' : 'pak ten den zbývalo'} ${incomplete && amount >= 1 ? 'nejvýš ' : ''}${text}`;
    return h('div', { class: 'impact' },
      h('p', {}, `Tímhle ${fatOf(shown.totals)} tuku, ${rest}.`),
      butter(day.diet, shown.totals.fat_high));
  };

  const drawQuestion = () => {
    const asked = !diary.isWaiting(shown) && analyses.available && shown.analysis?.question;
    fill(question, asked && h('section', { class: 'question' },
      h('h2', {}, asked.text),
      h('div', { class: 'choices' },
        asked.options.map((answer) => h('button', { type: 'button', onclick: () => analyse({ answer }) }, answer)),
        h('button', { type: 'button', class: 'link', onclick: () => keepingFood(() => api.skipQuestion(id, shown.revision)) }, 'Přeskočit'))));
  };

  const drawPortions = () => {
    const possible = shown.items.length > 0 && !diary.isWaiting(shown);
    const { factor } = portionOf(shown);
    const hint = possible && shown.verdict && fitting(shown.verdict, factor);
    fill(portions, possible && h('section', {},
      h('h2', {}, 'Kolik z toho bylo'),
      hint && h('p', { class: 'fitting' }, hint),
      h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' },
        PORTIONS.map(([size, label]) => h('button', {
          type: 'button', 'aria-pressed': String(size === factor), 'data-focus': `portion-${size}`,
          onclick: () => size !== factor && pick(size),
        }, label)))));
  };

  const drawContents = () => {
    const { items, totals, confidence } = shown;
    const value = (label, text) => h('div', {}, h('dt', {}, label), h('dd', {}, text));
    fill(contents, items.length > 0 && h('section', {},
      h('h2', {}, 'Z čeho se to skládá'),
      h('ul', { class: 'items' }, items.map((item) => h('li', {},
        h('span', {}, h('strong', {}, item.name), h('small', {}, `${grams(item.grams)}, ${kcal(item.kcal)}`)),
        h('span', { class: 'items-fat' }, fatOf(item), h('small', {}, 'tuku'))))),
      h('dl', { class: 'values' },
        value('Energie', kcal(totals.kcal)),
        value('Tuky', fatOf(totals)),
        value('Bílkoviny', grams(totals.protein)),
        value('Sacharidy', grams(totals.carbs)),
        value('Vláknina', grams(totals.fiber))),
      h('p', { class: 'hint' }, `${confidence === 'low' ? 'Tenhle odhad je hodně nejistý. ' : 'Hodnoty jsou odhad. '}Do limitu se počítá vyšší číslo.`)));
  };

  /** Drawn only when the state changes, so that it does not take a half-written note away. */
  const drawAgain = () => {
    const { analysis } = shown;
    const possible = analyses.available && analysis && !diary.isWaiting(shown) && analysis.photo?.large !== false;
    const failed = analysis?.state === 'failed';
    const state = possible ? `${analysis.state} ${analysis.note}` : '';
    if (again.dataset.state === state) return;
    again.dataset.state = state;
    if (!possible) {
      fill(again);
      return;
    }
    const note = h('textarea', { id: 'again-note', rows: 2, maxlength: 500, enterkeyhint: 'done' });
    note.value = analysis.note ?? '';
    const send = () => {
      const text = note.value.trim();
      return analyse({ precise: !failed || analysis.precise, ...(text !== (analysis.note ?? '') && { note: text }) });
    };
    fill(again, h('section', {},
      h('h2', {}, failed ? 'Zkusit to znovu' : 'Nesedí to?'),
      form({ button: failed ? 'Zkusit znovu' : 'Zkusit přesněji', onsubmit: send, quiet: !failed },
        field('Poznámka pro rozbor', note, failed ? null : 'Důkladnější rozbor nahradí současné hodnoty.'))));
  };

  const draw = () => {
    const picture = shown.analysis?.photo;
    const address = picture && api.photoAddress(picture, picture.large ? 'large' : 'small');
    if (photo.dataset.address !== String(address)) {
      photo.dataset.address = String(address);
      fill(photo, address && h('img', { src: address, alt: `Fotka: ${title(shown)}` }));
    }
    drawTop();
    drawQuestion();
    drawPortions();
    drawContents();
    drawAgain();
  };

  const refresh = refreshing(async () => {
    try {
      day = await diary.loadDay(date, today);
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      return 'offline';
    }
    const fresh = find(day);
    if (signal.aborted) return 'settled';
    if (!fresh) {
      location.replace(date === today ? '#/' : `#/den/${date}`);
      notice('Tenhle záznam už neexistuje.');
      return 'settled';
    }
    if (JSON.stringify(fresh) !== JSON.stringify(shown) || !top.hasChildNodes()) {
      shown = fresh;
      draw();
    } else drawTop();
    return diary.isWaiting(shown) ? 'waiting' : 'settled';
  }, signal);

  draw();
  refresh();
  return element;
}
