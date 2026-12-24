// Wording of the server's verdicts. The level and the reason are the server's,
// only the words around them are chosen here.

import { h, icon } from './dom.js';
import { grams, gramsLeft, gramsOf, plural, roundedReason, tied } from './format.js';

/** Before eating: "Můžu tohle?" */
const ADVICE = { ok: 'V\u00a0pohodě', careful: 'Opatrně', avoid: 'Radši ne' };

/** After eating nothing can be advised, only said what the meal was like. */
const DIARY = { ok: 'V\u00a0pohodě', careful: 'Na\u00a0hraně', avoid: 'Moc\u00a0tuku' };
/** Being careful for another reason than fat. */
const UNGENTLE = 'Nešetrné';
const UNSURE = 'Nejisté';
/** A harmless food in a meal that was over the limit already without it. */
const ALONE = 'Samo v\u00a0pohodě';

/** [name for the server, name for people] of what else than fat may matter. */
export const FLAGS = {
  fried: 'smažené',
  fatty_meat: 'tučné\u00a0maso',
  cream: 'smetana',
  alcohol: 'alkohol',
  spicy: 'ostré',
  bloating: 'nadýmavé',
};

/** Nothing speaks against it, only nobody has said whether it is fried and so on. */
export const isOnlyAsking = ({ causes }) => causes.length === 1 && causes[0] === 'unknown_flags';
/** What is known then, the same before eating and after. */
const FITS = 'Tuk se\u00a0vejde';

/** What is said at the food: it is not to blame for what was eaten before it. */
const own = (verdict) => verdict.alone ?? verdict;

function diaryWord({ verdict }) {
  const { level, causes } = own(verdict);
  // That it fits is not true once the meal is over the limit.
  if (isOnlyAsking({ causes })) return verdict.alone ? UNSURE : FITS;
  const byFat = ['meal', 'meal_so_far', 'day'].some((cause) => causes.includes(cause));
  if (verdict.alone && level === 'ok') return ALONE;
  if (level !== 'careful' || byFat) return DIARY[level];
  return causes.includes('flags') ? UNGENTLE : UNSURE;
}

/** Their names; none when nobody knows them (null), which only the verdict says. */
export const flagNames = (flags) => (flags ?? []).map((flag) => FLAGS[flag]).filter(Boolean);
const flagWords = (flags) => flagNames(flags).map((name) => `, ${name}`).join('');

const short = (level, word, rest) => h('span', { class: `verdict short ${level}` }, icon(level === 'asking' ? 'ask' : level),
  h('span', {}, h('strong', {}, word), rest));

/** One line for the day: the grams stand next to it. */
export const shortVerdict = (entry) => (isOnlyAsking(own(entry.verdict)) ? short('asking', diaryWord(entry), `, ${CAUSES.unknown_flags}`)
  : short(own(entry.verdict).level, diaryWord(entry), flagWords(entry.flags)));

/** In a few words, when neither the part that fits nor the flags say it. */
const CAUSES = { meal: 'dost\u00a0tuku', meal_so_far: 'dost\u00a0tuku s\u00a0tím, co\u00a0už\u00a0bylo', day: 'na\u00a0dnešek moc\u00a0tuku', incomplete: 'něco v\u00a0tom není započítané', unknown_flags: 'neví\u00a0se, jestli je smažené, tučné nebo ostré', doubt: 'hodnoty jsou nejisté' };
const why = ({ level, causes, portion }, flags) => shortFitting(portion) || flagWords(flags)
  || (level !== 'ok' && causes.map((cause) => CAUSES[cause]).filter(Boolean).slice(0, 1).map((text) => `, ${text}`).join('')) || '';

/** One line for a menu: how much of it would fit, or what else is wrong. */
export const shortAdvice = ({ verdict, flags }) => short(verdict.level, ADVICE[verdict.level], why(verdict, flags));
/** The same for a meal that was chosen because all of it fits: one thought, not two against each other. */
export const fittingAdvice = ({ verdict, flags }) => short(verdict.level, 'Vejde se', why(verdict, flags).replace(/^, /, ', jen pozor: '));
/**
 * When nothing is left all of a menu is too much, so only what a dish is by
 * itself is said; null when there is nothing against it.
 */
export function byItself({ verdict, flags }) {
  if (verdict.too_fat) return short('avoid', DIARY.avoid, flagWords(flags));
  if (flags === null) return short('asking', UNSURE, `, ${CAUSES.unknown_flags}`);
  return flags.length > 0 ? short('careful', UNGENTLE, flagWords(flags)) : null;
}
/** The answer in one sentence, for a screen reader. */
export const saidAdvice = ({ verdict }) => `${ADVICE[verdict.level]}. ${whole(verdict.reason)}`;

const whole = (reason) => tied(roundedReason(reason));
/** Why not, null when nothing speaks against the food itself: then it says only the grams. */
export const reasonOf = ({ causes, reason }) => (causes.every((cause) => cause === 'doubt') ? null : whole(reason));

const NAMES = {
  breakfast: 'Snídaně', morning_snack: 'Svačina', lunch: 'Oběd', afternoon_snack: 'Svačina', dinner: 'Večeře', late_snack: 'Svačina',
};
/** "Svačina ale už předtím byla přes limit: 81 z 15 g." */
function overBefore({ alone, meal_so_far: { meal, fat_high: high } }, limits) {
  const but = alone.level === 'ok' ? ' ale' : '';
  return `${NAMES[meal]}${but} už předtím ${meal === 'lunch' ? 'byl' : 'byla'} přes limit: ${gramsOf(high, limits.meal)}.`;
}

/** The word and the whole reason. */
export function fullVerdict(entry, limits) {
  const { verdict } = entry;
  const { level, reason } = own(verdict);
  const mark = isOnlyAsking(own(verdict)) ? 'ask' : level;
  const said = whole(reason);
  const isFine = verdict.alone && level === 'ok';
  return h('p', { class: `verdict ${mark === 'ask' ? 'asking' : level}` }, icon(mark),
    h('span', {},
      h('strong', {}, `${diaryWord(entry)}${isFine ? ',' : '.'}`),
      ` ${isFine ? said[0].toLowerCase() + said.slice(1) : said}`,
      verdict.alone && ` ${overBefore(verdict, limits)}`));
}

const inLarge = ({ level }, word, reason) => h('div', { class: `advice ${level}` },
  h('p', { class: 'advice-word' }, icon(level), h('strong', {}, word)),
  reason && h('p', {}, reason));

/** The answer to "Můžu tohle?", readable at arm's length. */
export const advice = ({ verdict }) => inLarge(verdict, ADVICE[verdict.level], reasonOf(verdict));
/** The same place once the dish was eaten. */
export const eatenAdvice = (dish, limits) => inLarge(own(dish.verdict), diaryWord(dish),
  [reasonOf(own(dish.verdict)), dish.verdict.alone && overBefore(dish.verdict, limits)].filter(Boolean).join(' '));

/** Then it is not a warning: what is true, and the question belongs under it. */
export const askingAdvice = () => h('div', { class: 'advice asking' }, h('p', { class: 'advice-word' }, h('strong', {}, FITS)));

const TO_MEAL = {
  breakfast: 'ke\u00a0snídani', morning_snack: 'k\u00a0dopolední svačině', lunch: 'k\u00a0obědu',
  afternoon_snack: 'k\u00a0odpolední svačině', dinner: 'k\u00a0večeři', late_snack: 'k\u00a0pozdní svačině',
};
/** "k večeři" */
export const forMeal = (meal) => TO_MEAL[meal];
const ON_MEAL = {
  breakfast: 'snídani', morning_snack: 'svačinu', lunch: 'oběd', afternoon_snack: 'svačinu', dinner: 'večeři', late_snack: 'svačinu',
};
/** "na svačinu" */
export const onMeal = (meal) => `na\u00a0${ON_MEAL[meal]}`;
/** Which limit has nothing left, `diet` is of the query. */
export const nothingLeft = ({ limit }, { now: { meal } }) => (limit === 'day' ? 'Dnešní limit je vyčerpaný.' : `Limit ${onMeal(meal)} je vyčerpaný.`);
/** "K večeři" */
export const toMeal = (meal) => TO_MEAL[meal][0].toUpperCase() + TO_MEAL[meal].slice(1);
const withoutValues = (count) => (count === 1 ? 'je zapsané i\u00a0jídlo' : `${count < 5 ? 'jsou zapsaná' : 'je zapsáno'} i\u00a0${plural(count, '', 'jídla', 'jídel')}`);
/**
 * "Na svačinu zbývá 12 g." of `diet` as in a query; null when it would say
 * nothing, because the meal has only begun and the day leaves it all.
 */
export function leftNow({ limits, meal_so_far: { missing }, now }) {
  // An answer kept by an older version does not have it.
  if (!now) return null;
  const { meal, left } = now;
  const on = onMeal(meal);
  const start = on[0].toUpperCase() + on.slice(1);
  return [
    left < limits.meal && (left > 0 ? `${start} zbývá ${missing > 0 && left >= 1 ? 'nejvýš ' : ''}${gramsLeft(left)}.` : `${start} už nezbývá nic.`),
    missing > 0 && `${toMeal(meal)} ${withoutValues(missing)} bez úplných hodnot.`,
  ].filter(Boolean).join(' ') || null;
}
/**
 * What was eaten at the same meal before, null when nothing or when the
 * verdict says it. Only the number: what it means for the food says the verdict.
 */
export function mealSoFar({ meal_so_far: before, alone, causes }) {
  if (!before) return null;
  // The verdict has its sum then.
  const isSaid = Boolean(alone) || causes.includes('meal_so_far');
  const { meal, fat_high: high, missing } = before;
  const start = toMeal(meal);
  return [
    high > 0 && !isSaid && `${start} už bylo ${high < 1 ? '' : 'nejvýš '}${grams(high)} tuku.`,
    missing > 0 && `${start} ${withoutValues(missing)} bez úplných hodnot, tuku může být víc.`,
  ].filter(Boolean).join(' ') || null;
}

const PARTS = [
  [1.4, 'vejde', 'porce a\u00a0půl', 'asi porce a\u00a0půl'],
  [0.9, 'vejde', 'jedna porce', 'asi jedna porce'],
  [0.7, 'vejdou', 'tři čtvrtiny', 'asi tři čtvrtiny porce'],
  [0.6, 'vejdou', 'dvě třetiny', 'asi dvě třetiny porce'],
  [0.42, 'vejde', 'půlka', 'asi půlka porce'],
  [0.3, 'vejde', 'třetina', 'asi třetina porce'],
  [0.2, 'vejde', 'čtvrtka', 'asi čtvrtka porce'],
  [0, 'nevejde', 'ani čtvrtka', 'ani čtvrtka porce'],
];
const partOf = (portion) => PARTS.find(([least]) => portion >= least);

/** For a list: "vejde se půlka", empty when all of it fits. */
function shortFitting(portion) {
  if (portion == null) return '';
  const [, verb, part] = partOf(portion);
  return `, ${verb}\u00a0se ${part}`;
}

/**
 * How much of a meal over the limit would fit; null when all of it. The server
 * means a part of what is written, `factor` turns it into a part of the whole
 * portion, which is what the buttons offer.
 */
export function fitting({ portion }, factor = 1) {
  if (portion == null) return null;
  const [, verb, , part] = partOf(portion * factor);
  return `Do limitu se ${verb} ${part}.`;
}
