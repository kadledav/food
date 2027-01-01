// One meal: what the model found in it and the few things to change.

import { setFat } from '../added-fat.js';
import { dayAddress } from '../address.js';
import { takeCorrectionBack } from '../amending.js';
import * as api from '../api.js';
import { asLeft, changesAtRest, dayInPhone, expectWeights, isChangeStuck, isChangeUnsent, isPartlyKnown, lacksMore } from '../as-left.js';
import * as diary from '../diary.js';
import { announce, cancel, confirmed, fill, h, notice, sheet } from '../dom.js';
import { resize, rewrite } from '../eating.js';
import { energyEffect, watched } from '../energy.js';
import { overLimits } from '../fitting.js';
import { grams, inHundred, kcal, mealName, named, said } from '../format.js';
import { isUncountedAt, noJudgement, uncountedWords, withUncounted } from '../holding.js';
import { balance, contents, eatenFat, failureWords, impact, isMeasured, mostFat, status, title } from '../parts.js';
import { isSame, portionChoices, portionOf, rememberPortion } from '../portion.js';
import { deleteEntry, queue } from '../queue.js';
import { withChanged } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
import { standing } from '../standing.js';
import { steady, untouched } from '../touch.js';
import { withoutWords } from '../unknowns.js';
import { fitting, fullVerdict, mealSoFar } from '../verdict.js';
import { weightsOnWay } from '../weighed.js';
import { changeWhen } from '../when.js';
import { addedFat } from './added-fat.js';
import { amounts } from './amount.js';
import { cameLate, corrected, correcting, correctionOnWay, correctionState, forgetCorrection, LATE, mayCome } from './correcting.js';
import { mealInDay, mealInRow } from './day-values.js';
import { feeling } from './feeling.js';
import { isNoteBest, noteLine, noteOnWay, noteWay } from './noting.js';
import { overSaid } from './over-limit.js';
import { remembered } from './remembered.js';
import { reusing } from './reusing.js';
import { uncounted } from './uncounted.js';

const CHANGED = 'Záznam se mezitím změnil. Tady je, jak vypadá teď.';

export async function entry({ date, id, session, signal }) {
  const { analyses } = session();
  const isToday = () => date === session().today;
  const find = (day) => day?.entries.find((one) => one.id === id);
  let day = diary.knownDay(date);
  if (!find(day)) day = await diary.loadDay(date, session().today);
  let shown = find(day);
  const gone = () => {
    if (shown) forgetCorrection(shown);
    location.replace(dayAddress(date));
    notice('Tenhle záznam už neexistuje.');
  };
  if (!shown) {
    gone();
    return h('div', {});
  }
  let offline = false;
  const told = standing();
  const here = `#/entries/${date}/${id}`;

  const photo = h('div', { class: 'entry-photo' });
  const top = h('div', {});
  /** The note, in the middle of what is on the top. */
  const noted = h('div', { class: 'entry-note' });
  const question = h('div', {});
  const portions = h('div', {});
  const added = addedFat(() => shown);
  const effect = h('div', {});
  const consists = h('div', {});
  const reuse = h('div', {});
  const felt = feeling();
  const correction = correcting({ present: () => shown, stopped: () => refresh(), refused: () => refresh(), again: () => mend() });
  /** On the screen itself only for a meal without values, else it is behind "Opravit". */
  const isThorough = () => Boolean(session().analyses.thorough?.meal);
  const again = repeating((request) => analyse(request), { isThorough });
  const bar = h('nav', { class: 'bar', 'aria-label': 'Zpět a\u00a0opravit' });
  const element = h('article', { class: 'entry' }, photo, top, correction.element, question, portions, added.element, effect, felt.element, again.element, consists, reuse,
    h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: () => remove() }, 'Smazat záznam')),
    bar);

  /** Was it analysed anew from this screen? Then the reason of a failure is a new one too. */
  let isTried = false;
  let busy = false;
  /** Runs a change that answers with the new entry, then shows its day. */
  const change = async (work) => {
    // Two changes at once would only refuse each other.
    if (busy) return;
    busy = true;
    element.setAttribute('aria-busy', 'true');
    let fresh;
    try {
      await changesAtRest(shown);
      fresh = await diary.change(work);
    } catch (problem) {
      // Only the entry itself knows whether it was done.
      if (problem.unreachable) refresh();
      if (!(problem instanceof api.Conflict)) throw problem;
      await refresh();
      throw new api.ApiError(CHANGED, problem.status);
    } finally {
      busy = false;
      element.removeAttribute('aria-busy');
    }
    if (fresh.date !== date) {
      location.replace(`#/entries/${fresh.date}/${id}`);
      return;
    }
    shown = fresh;
    day = withChanged(day, fresh);
    draw();
    await refresh();
  };

  const pick = (factor) => change(async () => {
    expectWeights(shown);
    return resize(shown, factor);
  });

  /** A change that leaves the food as it is. */
  const keepingFood = (work) => change(async () => {
    const portion = portionOf(shown);
    const fresh = await work();
    rememberPortion(fresh, portion);
    return fresh;
  });

  const move = () => changeWhen(shown, async (moment) => {
    const save = () => keepingFood(() => {
      const { title: name, flags, items } = shown;
      return rewrite(shown, { title: name, flags, items, ...moment });
    });
    // The values may have come meanwhile. They do not matter for the time, and
    // the second try already has them.
    await save().catch((problem) => {
      if (problem.status !== 409) throw problem;
      return save();
    });
  });

  const remove = async () => {
    const { revision, time, meal } = shown;
    // What still changes by itself is not a change of somebody else.
    const isStill = !busy && !diary.isWaiting(shown) && correctionOnWay(shown) === null && noteOnWay(shown) === null && !isChangeUnsent(shown);
    const isSafe = await deleteEntry({ id, revision: isStill ? revision : null }, { kind: 'meal', title: title(shown), moment: { date, time, meal } });
    // The way back does not lead to what is gone, on the day it can be undone.
    location.replace(dayAddress(date));
    if (!isSafe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo smaže.');
  };

  /**
   * To be called with the drawing of one thing of the meal: what it returns throws when another one has taken its place.
   * `look` gives its names and texts, nothing that another weight or an added fat changes.
   */
  const asDrawn = (look) => {
    const drawn = JSON.stringify(look());
    return () => { if (JSON.stringify(look()) !== drawn) throw new api.ApiError(CHANGED, 409); };
  };

  const analyse = (request, check = () => {}) => {
    isTried = true;
    return change(() => {
      check();
      return api.analyseAgain(id, { revision: shown.revision, ...request });
    });
  };

  /** All of the day that the screen counts with, to draw it again when another meal changes it. */
  const daySums = () => {
    const { day: { totals, missing, diet, energy, entries }, totals: waiting } = dayInPhone(day);
    return JSON.stringify([totals, missing, diet, energy, entries.map((one) => one.totals), waiting]);
  };
  let drawnSums = '';

  const drawTop = () => {
    drawnSums = daySums();
    const { analysis } = shown;
    const entry = asLeft(shown);
    const { day: whole, totals: waiting } = dayInPhone(day);
    const known = entry.items.length > 0;
    const before = entry.verdict && mealSoFar(entry.verdict, isUncountedAt(date, shown.meal, { id }));
    told.say(offline && `Bez signálu. Tohle je poslední známý stav. ${known && !diary.isWaiting(shown) ? `Množství, tuk navíc${analyses.available ? ', poznámka, oprava větou' : ''} a\u00a0potíže` : 'Potíže'} se odešlou samy, ostatní úpravy teď uložit nejde.`);
    fill(top,
      h('h1', {}, title(shown)),
      h('p', { class: 'entry-when' },
        h('span', {}, `${mealName(shown.meal)}, ${said(shown, session().today)}`),
        h('button', { type: 'button', class: 'link', 'data-focus': 'when', onclick: move }, 'Změnit')),
      diary.isWaiting(shown) && status('waiting', correctionState(shown) ? `Opravuje se: ${analysis.correction}. Zatím platí původní hodnoty.`
        : known ? 'Počítá se znovu, zatím platí původní hodnoty.' : 'Čeká se na hodnoty. Můžeš to zavřít, doplní se samy.'),
      analysis?.state === 'failed' && status('missing', correctionState(shown) ? analysis.failure.message
        : `${known ? 'Nový rozbor se nepovedl, platí původní hodnoty.' : 'Bez hodnot.'} ${failureWords(shown, { isNew: isTried, isOff: session().analyses.isOff })}`.trim()),
      known && mealInDay(entry, whole, { waiting, isPartly: isPartlyKnown(entry), uncounted: uncountedWords(date), isToday: isToday() }),
      corrected(shown, day.diet?.limits, () => change(() => takeCorrectionBack(shown))),
      shown.before_correction?.fat_twice && entry.added_fat && !diary.isWaiting(shown) && h('p', { class: 'day-line fat-twice' }, `Tuk navíc ${grams(entry.added_fat.grams)} zůstal.`,
        h('button', { type: 'button', class: 'link', 'data-focus': 'fat-twice', 'aria-label': 'Odebrat tuk navíc', onclick: () => setFat(shown, null) }, 'Odebrat?')),
      analysis?.state === 'failed' && !known && h('a', { class: 'button', href: `${here}/edit` }, 'Zapsat hodnoty ručně'),
      noted,
      // With the fat that is only in this phone yet it may be another one.
      entry !== shown && day.diet && status('waiting', noJudgement({ date, offline })),
      entry.verdict && day.diet && [fullVerdict(entry, day.diet.limits, { isPartial: uncountedWords(date) !== null, isMore: lacksMore(entry) }), uncounted(date)],
      before && h('p', { class: 'hint' }, before),
      withoutWords(shown.unknown) && h('p', { class: 'fitting' }, withoutWords(shown.unknown)));
    fill(effect, known && effectOf(entry, whole, isPartlyKnown(entry)));
    // A sheet that is open is about the same.
    weights.follow();
  };

  /** What `entry` does to its day, `all` is that day with it. With `isPartly` more of it was eaten than its values say. */
  const effectOf = (entry, all, isPartly) => {
    // It is just being deleted.
    if (!find(all)) return null;
    const whole = withUncounted(all, date);
    return [whole.diet && effectOnDay(entry, whole.diet, isPartly), energyOnDay(entry, whole, isPartly)];
  };

  const effectOnDay = ({ totals }, diet, isPartly) => {
    const { over, amount, text, bound } = balance(diet);
    const fat = eatenFat(totals, isPartly, diet.limits.meal);
    const beyond = `${isToday() ? 'nes jsi' : 'en den je to'} ${bound}${text} přes limit`;
    // It is a part of what is over, not all of it and more.
    if (over && totals.fat_high < amount) return impact(diet, totals.fat_high, `${isToday() ? 'D' : 'T'}${beyond}, z\u00a0toho tímhle ${isPartly ? fat : mostFat(totals, diet.limits.meal)}.`);
    const rest = over
      ? `${isToday() ? 'd' : 't'}${beyond}`
      : `${isToday() ? 'pak dnes zbývá' : date > session().today ? 'pak ten den zbývá' : 'pak ten den zbývalo'} ${bound}${text}`;
    return impact(diet, totals.fat_high, `Tímhle ${fat} tuku, ${rest}.`);
  };
  const energyOnDay = ({ totals }, whole, isPartly) => {
    const energy = watched(whole);
    return energy && energyEffect(totals, energy, { eaten: true, today: isToday(), isPartly });
  };

  let unit = 'g';
  const settleLabel = async (save, check) => {
    await keepingFood(async () => {
      check();
      return (await api.settleLabel(id, { revision: shown.revision, save, ...(save && { unit }) })).entry;
    });
    if (save) notice('Uloženo mezi vlastní potraviny.');
  };
  /** A product whose package the server has read; `check` is from `asDrawn`. */
  const label = ({ name, per_100: values }, check) => h('section', { class: 'question' },
    h('h2', {}, `Uložit výrobek ${named(name)} mezi vlastní potraviny?`),
    h('p', {}, `Podle obalu má ${inHundred(unit)} ${grams(values.fat_high ?? values.fat)} tuku a ${kcal(values.kcal)}.`),
    h('div', { class: 'choices' },
      h('button', { type: 'button', class: 'chip', 'aria-pressed': String(unit === 'ml'), 'data-focus': 'label-unit', onclick: () => { unit = unit === 'ml' ? 'g' : 'ml'; drawQuestion(); } }, 'tabulka je na 100\u00a0ml')),
    h('div', { class: 'choices' },
      h('button', { type: 'button', onclick: () => settleLabel(true, check) }, 'Uložit'),
      h('button', { type: 'button', class: 'link', onclick: () => settleLabel(false, check) }, 'Neukládat')));

  const drawQuestion = () => {
    const asked = !diary.isWaiting(shown) && analyses.available && shown.analysis?.question;
    const check = asDrawn(() => [shown.analysis?.question?.text, shown.analysis?.question?.options]);
    fill(question, shown.label && !diary.isWaiting(shown) && label(shown.label, asDrawn(() => [shown.label?.name, shown.label?.per_100])), asked && h('section', { class: 'question' },
      h('h2', {}, asked.text),
      h('div', { class: 'choices' },
        asked.options.map((answer) => h('button', { type: 'button', onclick: () => analyse({ answer }, check) }, answer)),
        h('button', { type: 'button', class: 'link', onclick: () => keepingFood(() => {
          check();
          return api.skipQuestion(id, shown.revision);
        }) }, 'Přeskočit'))));
  };

  const drawPortions = () => {
    const possible = shown.items.length > 0 && !diary.isWaiting(shown);
    const { factor } = portionOf(shown);
    const { verdict } = asLeft(shown);
    // Over the limit of the day it is too late for advice, and with something not counted nobody knows.
    const hint = possible && verdict && !verdict.alone && day.diet && uncountedWords(date) === null && !balance(dayInPhone(day).day.diet).over && fitting(verdict, factor);
    fill(portions, possible && h('section', {},
      h('h2', {}, 'Kolik z toho bylo'),
      hint && h('p', { class: 'fitting' }, hint),
      h('div', { class: 'choices portions', role: 'group', 'aria-label': 'Porce' },
        portionChoices(factor, hint && verdict.portion * factor).map(({ size, label, name }) => h('button', {
          type: 'button', 'aria-label': name, 'aria-pressed': String(isSame(size, factor)), 'data-focus': `portion-${size}`,
          onclick: () => !isSame(size, factor) && pick(size),
        }, label)))));
  };

  /** The server takes one change after another, and the later one would be about something else. */
  const isTextOnWay = () => correctionOnWay(shown) !== null || noteOnWay(shown)?.isRefused === false;
  const mayAdjust = () => shown.items.length > 0 && !diary.isWaiting(shown) && !isTextOnWay();

  const weights = amounts({
    shown: () => shown,
    mayChange: mayAdjust,
    moved: () => new api.ApiError(CHANGED, 409),
    effect: (entry, position) => {
      const limits = day.diet?.limits;
      const isPartly = isPartlyKnown(entry, position);
      const over = limits && overLimits(entry.items, entry, { limits, isOwn: (one) => one.id === id, isPartly });
      const all = withChanged(dayInPhone(day).day, entry);
      return [mealInRow(entry, limits, isPartly), effectOf(entry, all, isPartly), overSaid(over, limits, isPartly, entry.flags)];
    },
  });

  const proposal = (position) => {
    const check = asDrawn(() => [shown.items[position]?.name, shown.proposals?.find((one) => one.position === position)?.item.name]);
    return remembered(shown, position, day.diet?.limits, (apply) => change(() => {
      check();
      return api.settleProposal(id, { revision: shown.revision, position, apply });
    }));
  };

  const drawContents = () => fill(consists, weights.news(), shown.items.length > 0 && contents(asLeft(shown), day.diet?.limits,
    [isMeasured(shown) ? 'Hodnoty jsou podle obalu.' : shown.confidence === 'low' ? 'Tenhle odhad je hodně nejistý.' : 'Hodnoty jsou odhad.', day.diet && 'Do limitu se počítá vyšší číslo.'].filter(Boolean).join(' '),
    diary.isWaiting(shown) || isChangeStuck(shown) ? null : `${here}/edit`,
    // The server takes no answer while the model works.
    (position) => [weights.back(position), !diary.isWaiting(shown) && proposal(position)],
    weights.open));

  const drawAdded = () => {
    added.update(mayAdjust() ? shown : null, asLeft(shown));
  };
  /** What waits in this phone and changes the screen, also what was refused, to draw it only then. */
  const waitingChanges = () => {
    const left = asLeft(shown);
    return JSON.stringify([left.added_fat, left !== shown && left.items, weightsOnWay(shown), isChangeStuck(shown), mayAdjust(), left !== shown && noJudgement({ date, offline }), uncountedWords(date), isUncountedAt(date, shown.meal, { id }), lacksMore(shown)]);
  };
  let drawnChanges = '';

  /** While the model works, there is nothing to say about the values yet. */
  const drawCorrection = () => correction.update(analyses.available && shown.items.length > 0 && !diary.isWaiting(shown) ? shown : null);

  /** The analysis as something to repeat, null when it cannot be. */
  const repeatable = () => {
    const { analysis } = shown;
    // Without a photo and a note it was only corrected, so there is nothing to start from.
    const possible = analyses.available && analysis && !diary.isWaiting(shown) && analysis.photo?.large !== false && (analysis.photo || analysis.note);
    // A correction that failed says nothing about the estimate.
    return possible ? { ...analysis, state: correctionState(shown) ? 'done' : analysis.state } : null;
  };
  const drawAgain = () => again.update(shown.items.length === 0 ? repeatable() : null);

  /** A meal without values that failed has its note in the form to try it again. */
  const isNoteOffered = () => analyses.available && isNoteBest(asLeft(shown)) && correctionOnWay(shown) === null && !isChangeStuck(shown)
    && (diary.isWaiting(shown) ? !correctionState(shown) : shown.items.length > 0);
  const drawNote = () => {
    const isFailed = shown.analysis?.state === 'failed' && !correctionState(shown);
    fill(noted, noteLine(asLeft(shown), { isOffered: isNoteOffered(), retry: isFailed && repeatable() && (() => analyse({ precise: shown.analysis.precise })) }));
  };

  /** All ways to put the values right: for another food first, then for a small change. */
  const mend = () => {
    let sentence = null;
    const mayLeave = () => !sentence?.isWritten() || confirmed('Zahodit opravu?', 'Jídlo zůstane, jak je.', 'Zahodit', 'Nechat');
    return sheet('Opravit', (close, leave) => {
      const closeUp = () => {
        close();
        scrollTo({ top: 0, behavior: 'instant' });
      };
      const isAside = isNoteOffered();
      const leaveFor = async () => {
        const isLeft = await mayLeave();
        if (isLeft) close();
        return isLeft;
      };
      sentence = analyses.available ? correction.writing(closeUp, { isAside }) : null;
      const anew = repeating(async (request) => {
        await analyse(request);
        closeUp();
      }, { title: 'Nový rozbor', hint: 'Důkladnější rozbor začne znovu od začátku a nahradí i tvoje opravy. Jde vzít zpátky.', plainHint: 'Nový rozbor začne znovu od začátku a\u00a0nahradí i\u00a0tvoje opravy, přesnější být nemusí. Jde vzít zpátky.', isThorough });
      const analysis = repeatable();
      const opener = analysis && h('button', { type: 'button', onclick: () => {
        opener.replaceWith(anew.element);
        anew.update(analysis);
        anew.element.querySelector('textarea').focus();
      } }, 'Nový rozbor');
      return [
        isAside && noteWay(asLeft(shown), leaveFor),
        sentence?.element,
        h('a', { class: 'button', href: `${here}/edit` }, 'Upravit složení'),
        opener,
        cancel(leave),
      ].filter(Boolean);
    }, { mayLeave });
  };
  const drawBar = () => {
    const possible = shown.items.length > 0 && !diary.isWaiting(shown) && !isTextOnWay() && !isChangeStuck(shown);
    fill(bar, told.element, h('a', { class: 'button', href: dayAddress(date), 'data-focus': 'back' }, 'Zpět'),
      possible && (analyses.available ? h('button', { type: 'button', class: 'primary', 'data-focus': 'mend', onclick: mend }, 'Opravit')
        : h('a', { class: 'button primary', href: `${here}/edit`, 'data-focus': 'mend' }, 'Opravit')));
  };

  /** Stays the same one, so that what it says about a copy does not vanish. */
  let reuseSection = null;
  const draw = steady(() => {
    drawnChanges = waitingChanges();
    const { photo: first, more_photos: more = [] } = shown.analysis ?? {};
    const addresses = (first ? [first, ...more] : []).map((one) => api.photoAddress(one, one.large ? 'large' : 'small'));
    if (photo.dataset.address !== addresses.join()) {
      photo.dataset.address = addresses.join();
      const order = (index) => (addresses.length > 1 ? ` ${index + 1} z\u00a0${addresses.length}` : '');
      fill(photo, addresses.map((address, index) => {
        const image = () => h('img', { src: address, alt: `Fotka${order(index)}: ${title(shown)}` });
        return h('button', { type: 'button', 'aria-label': `Ukázat celou fotku${order(index)}`, onclick: () => whole(image()) }, image());
      }));
    }
    drawTop();
    drawNote();
    drawQuestion();
    drawPortions();
    drawAdded();
    felt.update(shown);
    drawContents();
    drawCorrection();
    fill(reuse, shown.items.length > 0 && (reuseSection ??= reusing(() => asLeft(shown), () => title(shown), signal)));
    drawAgain();
    drawBar();
  }, signal);

  const refresh = refreshing(async () => {
    try {
      day = await diary.loadDay(date, session().today);
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      await untouched();
      if (!offline && !signal.aborted) {
        offline = true;
        drawTop();
      }
      return 'offline';
    }
    await untouched();
    offline = false;
    const fresh = find(day);
    if (signal.aborted) return 'settled';
    if (!fresh) {
      gone();
      return 'settled';
    }
    if (JSON.stringify(fresh) !== JSON.stringify(shown) || !top.hasChildNodes()) {
      const wasChanged = (diary.isWaiting(shown) && shown.items.length > 0) || (cameLate(fresh) && !cameLate(shown));
      shown = fresh;
      draw();
      if (wasChanged && !diary.isWaiting(shown)) {
        // Who has cancelled it stands lower on the page and does not expect it.
        const say = cameLate(shown) ? notice : announce;
        say(shown.analysis?.failure?.message ?? `${cameLate(shown) ? LATE : correctionState(shown) ? 'Opraveno.' : 'Rozpoznáno znovu.'} Teď ${mostFat(shown.totals)} tuku, ${kcal(shown.totals.kcal)}.`);
      }
    } else {
      drawTop();
      felt.update(shown);
    }
    return diary.isWaiting(shown) || mayCome(shown) ? 'waiting' : 'settled';
  }, signal);

  queue.addEventListener('change', steady(() => {
    if (waitingChanges() !== drawnChanges) {
      drawnChanges = waitingChanges();
      drawTop();
      drawPortions();
      drawContents();
    } else if (daySums() !== drawnSums) {
      drawTop();
      drawPortions();
    }
    drawAdded();
    felt.update(shown);
    drawCorrection();
    drawNote();
    drawBar();
  }, signal), { signal });
  /** Another meal has got to the server or is deleted there: the diary knows, and the `change` that follows draws it. */
  const followDay = () => {
    const known = diary.knownDay(date);
    if (find(known)) day = known;
  };
  for (const type of ['gone', 'spared']) {
    queue.addEventListener(type, () => {
      followDay();
      refresh();
    }, { signal });
  }
  queue.addEventListener('sent', ({ detail: { job } }) => {
    if (job.entry?.id !== id) {
      followDay();
      return;
    }
    // The queue has told the diary first.
    day = diary.knownDay(date) ?? day;
    shown = find(day) ?? shown;
    draw();
    refresh();
  }, { signal });

  // Mostly because somebody has changed it, so what is shown is old.
  queue.addEventListener('refused', ({ detail: { job } }) => { if (job.entry?.id === id) refresh(); }, { signal });

  draw();
  refresh();
  return element;
}

const whole = (image) => sheet('Fotka', (close) => [
  h('div', { class: 'whole-photo' }, image),
  h('button', { type: 'button', onclick: close }, 'Zavřít'),
]);
