// "Doplnit podle obalu": the values of a product as they stand on its package
// become an own food, which the barcode finds from then on. It can be saved
// without a signal too.

import { ApiError } from '../api.js';
import { h, onLeaving } from '../dom.js';
import { number, printed } from '../format.js';
import { foodOnWay, savePackage } from '../packages.js';
import { meetPerson } from '../person.js';
import { ready, unsent } from '../queue.js';
import { Changed } from '../saved.js';
import { answerOf, keepTyped, lookAgain, scanOf } from '../scans.js';
import { foodForm } from './foods.js';
import { gone } from './product.js';

/** So long after the last letter it is kept. */
const PAUSE_MS = 500;

/** Which values each doubt is about; about the fat its upper estimate says it. */
const DOUBTED = { kj_as_kcal: ['kcal'], energy: ['kcal'], two_energies: ['kcal'], parts: ['carbs'], per_serving: ['kcal', 'protein', 'carbs', 'fat'] };
/** {name: hint} of the values that have to be read from the package. */
function doubtedValues({ per_100: values, doubts }) {
  const names = new Set(doubts.flatMap(({ code }) => DOUBTED[code] ?? []));
  if (values.fat_high > values.fat) names.add('fat');
  return Object.fromEntries([...names].filter((name) => values[name] !== null).map((name) => {
    const text = `${number(values[name])}\u00a0${name === 'kcal' ? 'kcal' : 'g'}`;
    const most = name === 'fat' && values.fat_high > values.fat ? `, možná až ${number(values.fat_high)}\u00a0g` : '';
    return [name, `Nejisté: ${text}${most}. Opiš to z obalu.`];
  }));
}

/**
 * `key` is the scan that it is about, or the values themselves (a job `food`)
 * when they were refused after the scan was written down.
 */
export async function packageForm({ key, guard, signal }) {
  await Promise.all([ready(), meetPerson().catch((problem) => { if (!(problem instanceof ApiError) || !problem.passing) throw problem; })]);
  const scan = scanOf(key);
  const job = scan ?? unsent('food').find((one) => one.key === key);
  if (!job) return gone();
  const { barcode } = job;
  /** What was saved here before and the server does not have yet. */
  const waiting = foodOnWay(barcode);
  const shown = (scan && answerOf(scan)?.product) ?? null;
  const start = waiting?.content ?? shown;
  const stored = waiting ? waiting.stored : shown?.food ?? null;
  const address = scan ? `#/scan/${key}` : '#/';
  // Each letter costs a write, so they come together.
  let typed = job.typed ?? null;
  let timer = 0;
  const keepNow = () => {
    clearTimeout(timer);
    timer = 0;
    return keepTyped(key, typed);
  };
  const flush = () => { if (timer) keepNow(); };
  onLeaving(flush, signal);
  signal.addEventListener('abort', flush);
  let said = '';
  return foodForm({
    heading: stored || waiting ? 'Upravit potravinu' : shown ? 'Doplnit podle obalu' : 'Hodnoty z obalu',
    intro: [
      waiting?.state === 'refused' && h('p', { class: 'error' }, waiting.problem),
      h('p', { class: 'hint' }, `Opiš hodnoty z tabulky na obalu. Uloží se mezi vlastní potraviny a příště je najde kód ${printed(barcode)}.`),
    ],
    stored,
    clash: waiting?.instead ?? null,
    start: start && { name: start.name, per_100: start.per_100, unit: start.unit, flags: start.flags },
    doubted: shown && !shown.food && !waiting ? doubtedValues(shown) : {},
    code: barcode,
    // Of a new one it is asked next to its verdict, if the data do not say it.
    asksFlags: stored !== null,
    typed,
    keep: (texts) => {
      typed = texts;
      clearTimeout(timer);
      if (texts) timer = setTimeout(keepNow, PAUSE_MS);
      else keepNow();
    },
    guard,
    back: address,
    save: async (what) => {
      const { job: left, safe } = await savePackage(barcode, what);
      if (left?.state === 'refused') throw left.instead ? new Changed(left.instead, { message: left.problem }) : new ApiError(left.problem, 422);
      said = !left ? 'Uloženo mezi vlastní potraviny.' : safe ? 'Uloženo v\u00a0telefonu, odešle se samo.' : 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se hodnoty odešlou.';
    },
    saved: async (leave) => {
      clearTimeout(timer);
      timer = 0;
      if (scan) await lookAgain(key);
      leave(address, said);
    },
  }).element;
}
