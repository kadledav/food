// Values that the phone knew from before a correction, asked about before they
// are saved: nothing old is written without the person saying so.

import { ApiError, LoginNeeded } from '../api.js';
import { cancel, h, question, sheet } from '../dom.js';
import { flagWordsOf } from '../flags.js';
import { listed, named, shortDay } from '../format.js';
import { amountWords } from '../parts.js';
import { checkOld } from '../repertoire.js';

/** The sheet comes up under a finger that may be tapping for the second time, so it takes no answer sooner than it can be read. */
const MOMENT_MS = 800;

/** Values that `amountWords` does not say. */
const OTHERS = { protein: 'bílkoviny', carbs: 'sacharidy', fiber: 'vláknina', saturated_fat: 'nasycené tuky', sugars: 'cukry', salt: 'sůl' };

/** Inside a sentence. */
const saidFlags = (flags) => (flags ? flagWordsOf(flags).replace(/^./, (letter) => letter.toLowerCase()) : 'neví se, co v\u00a0tom je');

/** The sheet with `text` and `choices` [[label, answer]], the first one stands out. Resolves to the answer, null when the person wants none yet. */
async function chosen(title, text, choices, signal) {
  let answer = null;
  await sheet(title, (close) => {
    const buttons = [
      ...choices.map(([label, is], index) => h('button', { type: 'button', class: index === 0 && choices.length > 1 && 'primary', onclick: () => { answer = is; close(); } }, label)),
      cancel(close),
    ];
    for (const button of buttons) button.disabled = true;
    setTimeout(() => { for (const button of buttons) button.disabled = false; }, MOMENT_MS);
    return [...text, ...buttons];
  }, { signal });
  return answer;
}

const LEAVE = ['Nechat moje', 'leave'];

/** The diary has something else. */
function aboutOther({ old, here }, { now: fresh, isOther, differs, hasOtherFlags }, signal) {
  if (!fresh) {
    return chosen('V\u00a0deníku už to není', [
      h('p', {}, `${named(old.name)} někdo mezitím smazal nebo přejmenoval.`),
      h('p', {}, `Tady je ${amountWords(here)}.`),
    ], [LEAVE], signal);
  }
  if (!isOther) {
    return chosen('V\u00a0deníku je to jinak označené', [
      h('p', {}, `U\u00a0${named(old.name)} je v\u00a0deníku teď: `, h('strong', {}, saidFlags(fresh.flags)), '.'),
      h('p', {}, 'Množství a\u00a0hodnoty zůstanou, jak jsou tady.'),
    ], [['Označit stejně', 'takeFlags'], LEAVE], signal);
  }
  const others = differs.filter((name) => name in OTHERS).map((name) => OTHERS[name]);
  return chosen('V\u00a0deníku jsou jiné hodnoty', [
    h('p', {}, `${named(old.name)} má v\u00a0deníku teď `, h('strong', {}, amountWords(fresh)), `.${hasOtherFlags && fresh.flags ? ` ${flagWordsOf(fresh.flags)}.` : ''}`),
    h('p', {}, `Tady je ${amountWords(here)}.${others.length > 0 ? ` Liší se ${listed(others)}.` : ''}`),
    old.typed.includes('grams') && h('p', { class: 'hint' }, 'Hodnoty z\u00a0deníku se přepočítají na tvoje množství.'),
  ], [['Vzít hodnoty z\u00a0deníku', 'take'], LEAVE], signal);
}

/** The server answers, but not this. */
const aboutUnsure = ({ old, here, areTheirs }, signal) => chosen('Nejde ověřit, jestli to platí', [
  areTheirs ? h('p', {}, `Hodnoty jsou tvoje, ale deník teď neodpověděl, jestli u\u00a0${named(old.name)} není třeba smažené nebo ostré.`)
    : h('p', {}, `Hodnoty pro ${named(old.name)} jsou z\u00a0telefonu, k\u00a0${shortDay(old.asOf)}, a\u00a0deník teď neodpověděl, jestli se mezitím nezměnily.`),
  h('p', {}, `Tady je ${amountWords(here)}.`),
], [['Zkusit znovu', 'again'], LEAVE], signal);

/** What the diary has, null when it does not say. Without a signal nothing can be saved either, so that is thrown. */
async function looked(old, here) {
  try {
    return await checkOld(old, here);
  } catch (problem) {
    if (!(problem instanceof ApiError) || problem instanceof LoginNeeded || problem.unreachable) throw problem;
    return null;
  }
}

/** Resolves to whether `one` is settled. */
async function settledOne(one, flags, signal) {
  for (;;) {
    const found = await looked(one.old, { ...one.here, flags: flags() });
    // Somebody is asked something else meanwhile, or is gone.
    if (signal.aborted) return false;
    const answer = !found ? await aboutUnsure(one, signal) : found.isOther || found.hasOtherFlags ? await aboutOther(one, found, signal) : 'leave';
    if (answer === null) return false;
    if (answer === 'again') continue;
    if (answer === 'take') one.take(found.now);
    else if (answer === 'takeFlags') one.takeFlags(found.now.flags);
    else one.leave();
    return true;
  }
}

/**
 * Asks about each of `unconfirmed`, as `itemsField` gives them, that is something else in the diary now. Resolves to
 * whether all is settled; it is not when the person is asked something else meanwhile. `flags()` are those of the whole
 * meal, with `areFlagsSaid` the person has said them.
 */
export const settledOld = (unconfirmed, { areFlagsSaid, flags }) => question(async (signal) => {
  for (const one of unconfirmed) {
    if (one.areTheirs && areFlagsSaid) one.leave();
    else {
      const old = { ...one.old, typed: [...one.old.typed, ...(areFlagsSaid ? ['flags'] : [])] };
      if (!await settledOne({ ...one, old }, flags, signal)) return false;
    }
  }
  return true;
});
