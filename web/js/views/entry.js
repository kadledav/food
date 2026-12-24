// One meal: what the model found in it and the few things to change.

import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, notice, sheet } from '../dom.js';
import { form } from '../form.js';
import { mealName, said } from '../format.js';
import { balance, contents, fatRange, impact, status, title } from '../parts.js';
import { PORTIONS, portionOf, rememberPortion, scaled } from '../portion.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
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
  const consists = h('div', {});
  const again = repeating((request) => analyse(request));
  const element = h('article', { class: 'entry' }, photo, top, question, portions, effect, consists, again.element,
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
    const fresh = await api.changeEntry(id, { revision, date, time, meal, title: name, flags, portion: factor, items: scaled(items, factor) });
    rememberPortion(fresh, { items });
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
        h('span', {}, `${mealName(shown.meal)}, ${said(shown, today)}`),
        h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: move }, 'Změnit')),
      diary.isWaiting(shown) && status('waiting', known ? 'Počítá se znovu, zatím platí původní hodnoty.' : 'Čeká se na hodnoty. Můžeš to zavřít, doplní se samy.'),
      analysis?.state === 'failed' && status('missing', `${known ? 'Nový rozbor se nepovedl, platí původní hodnoty.' : 'Bez hodnot.'} ${analysis.failure.message}`),
      shown.verdict && fullVerdict(shown));
    fill(effect, known && day.diet && effectOnDay());
  };

  const effectOnDay = () => {
    const { over, amount, text } = balance(day.diet);
    const incomplete = day.missing > 0;
    const rest = over
      ? `${date === today ? 'dnes jsi' : 'ten den je to'} ${text} přes limit`
      : `${date === today ? 'pak dnes zbývá' : 'pak ten den zbývalo'} ${incomplete && amount >= 1 ? 'nejvýš ' : ''}${text}`;
    return impact(day.diet, shown.totals.fat_high, `Tímhle ${fatRange(shown.totals, day.diet.limits)} tuku, ${rest}.`);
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

  const drawContents = () => fill(consists, shown.items.length > 0 && contents(shown, day.diet?.limits,
    `${shown.confidence === 'low' ? 'Tenhle odhad je hodně nejistý. ' : 'Hodnoty jsou odhad. '}Do limitu se počítá vyšší číslo.`));

  const drawAgain = () => {
    const { analysis } = shown;
    const possible = analyses.available && analysis && !diary.isWaiting(shown) && analysis.photo?.large !== false;
    again.update(possible ? analysis : null);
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
