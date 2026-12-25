// Values that the phone knew from before a correction, asked about once the
// server answers: nothing old is saved without the person saying so.

import { cancel, h, sheet } from '../dom.js';
import { flagWordsOf } from '../flags.js';
import { listed, named } from '../format.js';
import { amountWords } from '../parts.js';
import { checkOld } from '../repertoire.js';

/** The sheet comes up under a finger that may be tapping for the second time, so it takes no answer sooner than it can be read. */
const MOMENT_MS = 800;

/** Values that `amountWords` does not say. */
const OTHERS = { protein: 'bílkoviny', carbs: 'sacharidy', fiber: 'vláknina', saturated_fat: 'nasycené tuky', sugars: 'cukry', salt: 'sůl' };

/** Resolves to `take`, `leave`, or null when the person wants neither yet. */
async function chosen({ old, here }, { now: fresh, differs }) {
  const others = differs.filter((name) => name in OTHERS).map((name) => OTHERS[name]);
  let answer = null;
  const hasOtherFlags = fresh?.flags && JSON.stringify(fresh.flags) !== JSON.stringify(old.flags);
  const isScaled = old.typed.includes('grams');
  await sheet(fresh ? 'V\u00a0deníku jsou jiné hodnoty' : 'V\u00a0deníku už to není', (close) => {
    const choice = (text, is, look) => h('button', { type: 'button', class: look, onclick: () => { answer = is; close(); } }, text);
    const buttons = [
      fresh && choice('Vzít hodnoty z\u00a0deníku', 'take', 'primary'),
      choice('Nechat moje', 'leave', false),
      cancel(close),
    ].filter(Boolean);
    for (const button of buttons) button.disabled = true;
    setTimeout(() => { for (const button of buttons) button.disabled = false; }, MOMENT_MS);
    return [
      fresh ? h('p', {}, `${named(old.name)} má v\u00a0deníku teď `, h('strong', {}, amountWords(fresh)), `.${hasOtherFlags ? ` ${flagWordsOf(fresh.flags)}.` : ''}`)
        : h('p', {}, `${named(old.name)} někdo mezitím smazal nebo přejmenoval.`),
      h('p', {}, `Tady je ${amountWords(here)}.${others.length > 0 ? ` Liší se ${listed(others)}.` : ''}`),
      fresh && isScaled && h('p', { class: 'hint' }, 'Hodnoty z\u00a0deníku se přepočítají na tvoje množství.'),
      ...buttons,
    ];
  });
  return answer;
}

/**
 * Asks about each of `unconfirmed`, as `itemsField` gives them, that is something else in the diary now. Resolves to
 * whether all is settled. With `areFlagsSaid` the person has said themselves what is in the meal; `isHere` says
 * whether the screen is still there after the server has answered.
 */
export async function settledOld(unconfirmed, { areFlagsSaid, isHere }) {
  for (const { old: before, here, settle } of unconfirmed) {
    const old = { ...before, typed: [...before.typed, ...(areFlagsSaid ? ['flags'] : [])] };
    const found = await checkOld(old, here);
    if (!isHere()) return false;
    const answer = found.changed ? await chosen({ old, here }, found) : 'leave';
    if (answer === null) return false;
    settle(answer === 'take' ? found.now : null);
  }
  return true;
}
