// One meal: what the model found in it and the few things to change.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { confirmed, fill, h, notice, sheet } from '../dom.js';
import { resize, rewrite } from '../eating.js';
import { grams, kcal, mealName, said } from '../format.js';
import { energyEffect, watched } from '../energy.js';
import { balance, contents, fatRange, impact, status, title } from '../parts.js';
import { isSame, portionChoices, portionOf, rememberPortion } from '../portion.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
import { orGone } from '../saved.js';
import { fitting, fullVerdict, mealSoFar } from '../verdict.js';
import { changeWhen } from '../when.js';
import { reusing } from './reusing.js';

export async function entry({ date, id, session, signal }) {
  const { analyses } = session();
  const isToday = () => date === session().today;
  const find = (day) => day?.entries.find((one) => one.id === id);
  let day = diary.knownDay(date);
  if (!find(day)) day = await diary.loadDay(date, session().today);
  let shown = find(day);
  const gone = () => {
    location.replace(dayAddress(date));
    notice('Tenhle záznam už neexistuje.');
  };
  if (!shown) {
    gone();
    return h('div', {});
  }
  let offline = false;
  const here = `#/zaznam/${date}/${id}`;

  const photo = h('div', { class: 'entry-photo' });
  const top = h('div', {});
  const question = h('div', {});
  const portions = h('div', {});
  const effect = h('div', {});
  const consists = h('div', {});
  const reuse = h('div', {});
  const again = repeating((request) => analyse(request));
  const element = h('article', { class: 'entry' }, photo, top, question, portions, effect, consists, reuse, again.element,
    h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: () => remove() }, 'Smazat záznam')),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: dayAddress(date) }, isToday() ? 'Zpět na dnešek' : 'Zpět na den')));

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
      throw new api.ApiError('Záznam se mezitím změnil. Tady je, jak vypadá teď.', problem.status);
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

  const pick = (factor) => change(() => resize(shown, factor));

  /** A change that leaves the food as it is. */
  const keepingFood = (work) => change(async () => {
    const portion = portionOf(shown);
    const fresh = await work();
    rememberPortion(fresh, portion);
    return fresh;
  });

  const move = () => changeWhen(shown, async (moment) => {
    const save = () => keepingFood(() => {
      const { revision, title: name, flags, items } = shown;
      return rewrite(id, revision, { title: name, flags, items, ...moment });
    });
    // The values may have come meanwhile. They do not matter for the time, and
    // the second try already has them.
    await save().catch((problem) => {
      if (problem.status !== 409) throw problem;
      return save();
    });
  });

  const remove = async () => {
    if (!await confirmed('Smazat záznam?', `${title(shown)} zmizí z jídelníčku${shown.analysis?.photo ? ' i s fotkou' : ''}. Vrátit to nejde.`, 'Smazat', 'Nechat')) return;
    await diary.change(() => api.removeEntry(id).catch(orGone));
    // The way back does not lead to what is gone.
    location.replace(dayAddress(date));
    notice('Záznam je smazaný.');
  };

  const analyse = (request) => change(() => api.analyseAgain(id, { revision: shown.revision, ...request }));

  const drawTop = () => {
    const { analysis } = shown;
    const known = shown.items.length > 0;
    fill(top,
      offline && status('missing', 'Bez signálu. Tohle je poslední známý stav, změny teď uložit nejde.'),
      h('h1', {}, title(shown)),
      h('p', { class: 'entry-when' },
        h('span', {}, `${mealName(shown.meal)}, ${said(shown, session().today)}`),
        h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: move }, 'Změnit')),
      diary.isWaiting(shown) && status('waiting', known ? 'Počítá se znovu, zatím platí původní hodnoty.' : 'Čeká se na hodnoty. Můžeš to zavřít, doplní se samy.'),
      analysis?.state === 'failed' && status('missing', `${known ? 'Nový rozbor se nepovedl, platí původní hodnoty.' : 'Bez hodnot.'} ${analysis.failure.message}`),
      analysis?.state === 'failed' && !known && h('a', { class: 'button', href: `${here}/upravit` }, 'Zapsat hodnoty ručně'),
      shown.verdict && fullVerdict(shown),
      shown.verdict && mealSoFar(shown.verdict, true) && h('p', { class: 'hint' }, mealSoFar(shown.verdict, true)));
    fill(effect, known && day.diet && effectOnDay(), known && energyOnDay());
  };

  const effectOnDay = () => {
    const { over, text, bound } = balance(day.diet);
    const rest = over
      ? `${isToday() ? 'dnes jsi' : 'ten den je to'} ${bound}${text} přes limit`
      : `${isToday() ? 'pak dnes zbývá' : date > session().today ? 'pak ten den zbývá' : 'pak ten den zbývalo'} ${bound}${text}`;
    return impact(day.diet, shown.totals.fat_high, `Tímhle ${fatRange(shown.totals, day.diet.limits)} tuku, ${rest}.`);
  };
  const energyOnDay = () => {
    const energy = watched(day);
    return energy && energyEffect(shown.totals, energy, { eaten: true, today: isToday() });
  };

  const settleLabel = async (save) => {
    await keepingFood(async () => (await api.settleLabel(id, { revision: shown.revision, save })).entry);
    if (save) notice('Uloženo mezi vlastní potraviny.');
  };
  /** A product whose package the server has read. */
  const label = ({ name, per_100: values }) => h('section', { class: 'question' },
    h('h2', {}, `Uložit ${name} mezi vlastní potraviny?`),
    h('p', {}, `Podle obalu má ve 100\u00a0g ${grams(values.fat_high ?? values.fat)} tuku a ${kcal(values.kcal)}.`),
    h('div', { class: 'choices' },
      h('button', { type: 'button', onclick: () => settleLabel(true) }, 'Uložit'),
      h('button', { type: 'button', class: 'link', onclick: () => settleLabel(false) }, 'Neukládat')));

  const drawQuestion = () => {
    const asked = !diary.isWaiting(shown) && analyses.available && shown.analysis?.question;
    fill(question, shown.label && !diary.isWaiting(shown) && label(shown.label), asked && h('section', { class: 'question' },
      h('h2', {}, asked.text),
      h('div', { class: 'choices' },
        asked.options.map((answer) => h('button', { type: 'button', onclick: () => analyse({ answer }) }, answer)),
        h('button', { type: 'button', class: 'link', onclick: () => keepingFood(() => api.skipQuestion(id, shown.revision)) }, 'Přeskočit'))));
  };

  const drawPortions = () => {
    const possible = shown.items.length > 0 && !diary.isWaiting(shown);
    const { factor } = portionOf(shown);
    // Over the limit of the day it is too late for advice.
    const hint = possible && shown.verdict && day.diet && !balance(day.diet).over && fitting(shown.verdict, factor);
    fill(portions, possible && h('section', {},
      h('h2', {}, 'Kolik z toho bylo'),
      hint && h('p', { class: 'fitting' }, hint),
      h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' },
        portionChoices(factor, hint && shown.verdict.portion * factor).map(({ size, label, name }) => h('button', {
          type: 'button', 'aria-label': name, 'aria-pressed': String(isSame(size, factor)), 'data-focus': `portion-${size}`,
          onclick: () => !isSame(size, factor) && pick(size),
        }, label)))));
  };

  const drawContents = () => fill(consists, shown.items.length > 0 && contents(shown, day.diet?.limits,
    [shown.confidence === 'low' ? 'Tenhle odhad je hodně nejistý.' : 'Hodnoty jsou odhad.', day.diet && 'Do limitu se počítá vyšší číslo.'].filter(Boolean).join(' '),
    diary.isWaiting(shown) ? null : `${here}/upravit`));

  const drawAgain = () => {
    const { analysis } = shown;
    const possible = analyses.available && analysis && !diary.isWaiting(shown) && analysis.photo?.large !== false;
    again.update(possible ? analysis : null);
  };

  /** Stays the same one, so that what it says about a copy does not vanish. */
  let reuseSection = null;
  const draw = () => {
    const picture = shown.analysis?.photo;
    const address = picture && api.photoAddress(picture, picture.large ? 'large' : 'small');
    if (photo.dataset.address !== String(address)) {
      photo.dataset.address = String(address);
      const image = () => h('img', { src: address, alt: `Fotka: ${title(shown)}` });
      fill(photo, address && h('button', { type: 'button', 'aria-label': 'Ukázat celou fotku', onclick: () => whole(image()) }, image()));
    }
    drawTop();
    drawQuestion();
    drawPortions();
    drawContents();
    fill(reuse, shown.items.length > 0 && (reuseSection ??= reusing(() => shown, () => title(shown), signal)));
    drawAgain();
  };

  const refresh = refreshing(async () => {
    try {
      day = await diary.loadDay(date, session().today);
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      if (!offline && !signal.aborted) {
        offline = true;
        drawTop();
      }
      return 'offline';
    }
    offline = false;
    const fresh = find(day);
    if (signal.aborted) return 'settled';
    if (!fresh) {
      gone();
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

const whole = (image) => sheet('Fotka', (close) => [
  h('div', { class: 'whole-photo' }, image),
  h('button', { type: 'button', onclick: close }, 'Zavřít'),
]);
