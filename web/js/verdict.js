// Wording of the server's verdicts. The level and the reason are the server's,
// only the words around them are chosen here.

import { h, icon } from './dom.js';
import { roundedReason, tied } from './format.js';

/** Before eating: "Můžu tohle?" */
export const ADVICE = { ok: 'V\u00a0pohodě', careful: 'Opatrně', avoid: 'Radši ne' };

/** After eating nothing can be advised, only said what the meal was like. */
const DIARY = { ok: 'V\u00a0pohodě', careful: 'Na\u00a0hraně', avoid: 'Moc\u00a0tuku' };
/** Being careful for another reason than fat. */
const UNGENTLE = 'Nešetrné';
const UNSURE = 'Nejisté';

const FLAGS = {
  fried: 'smažené',
  fatty_meat: 'tučné\u00a0maso',
  cream: 'smetana',
  alcohol: 'alkohol',
  spicy: 'ostré',
  bloating: 'nadýmavé',
};

/** `flags` are null when nobody looked for them. */
function diaryWord({ verdict: { level, reason }, flags }) {
  const byFat = /\d\s?g tuku/.test(reason);
  if (level !== 'careful' || byFat) return DIARY[level];
  return flags ? UNGENTLE : UNSURE;
}

/** One line for a list: the grams stand next to it. */
export function shortVerdict(entry) {
  const names = (entry.flags ?? []).map((flag) => FLAGS[flag]).filter(Boolean);
  const { level } = entry.verdict;
  return h('p', { class: `verdict short ${level}` }, icon(level),
    h('span', {}, h('strong', {}, diaryWord(entry)), names.map((name) => `, ${name}`).join('')));
}

/** The word and the whole reason. */
export function fullVerdict(entry) {
  const { level, reason } = entry.verdict;
  return h('p', { class: `verdict ${level}` }, icon(level),
    h('span', {}, h('strong', {}, `${diaryWord(entry)}.`), ` ${tied(roundedReason(reason))}`));
}

const PARTS = [
  [1.4, 'asi porce a\u00a0půl'],
  [0.9, 'asi jedna porce'],
  [0.7, 'asi tři čtvrtiny porce'],
  [0.6, 'asi dvě třetiny porce'],
  [0.42, 'asi půlka porce'],
  [0.3, 'asi třetina porce'],
  [0.2, 'asi čtvrtka porce'],
];

/**
 * How much of a meal over the limit would fit; null when all of it. The server
 * means a part of what is written, `factor` turns it into a part of the whole
 * portion, which is what the buttons offer.
 */
export function fitting({ portion }, factor) {
  if (portion == null) return null;
  const part = PARTS.find(([least]) => portion * factor >= least);
  return part ? `Do limitu se vejde ${part[1]}.` : 'Do limitu se nevejde ani čtvrtka porce.';
}
