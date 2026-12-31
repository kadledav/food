// Wording of the server's verdicts. The level and the reason are the server's,
// only the words around them are chosen here.

import { h, icon } from './dom.js';
import { grams, gramsLeft, gramsOf, number, plural, roundedReason, tied } from './format.js';

/** Before eating: "Můžu tohle?" */
const ADVICE = { ok: 'V\u00a0pohodě', careful: 'Opatrně', avoid: 'Radši ne' };

const TOO_FAT = 'Moc\u00a0tuku';
const UNGENTLE = 'Nešetrné';
const UNSURE = 'Nejisté';
/** What is known when nobody has said how it was made, the same before eating and after. */
const FITS = 'Tuk se\u00a0vejde';
/** After eating nothing can be advised, only said what the meal was like. Which one it is says the server, by `said`: the notifications say the same. */
const DIARY = { fine: 'V\u00a0pohodě', fine_alone: 'Samo v\u00a0pohodě', too_fat: TOO_FAT, edge: 'Na\u00a0hraně', fits: FITS, ungentle: UNGENTLE, unsure: UNSURE };
/** For what the phone keeps from a version whose server did not say it. */
const BY_LEVEL = { ok: DIARY.fine, careful: UNSURE, avoid: TOO_FAT };

/** [name for the server, name for people] of what else than fat may matter. */
export const FLAGS = {
  fried: 'smažené',
  fatty_meat: 'tučné\u00a0maso',
  cream: 'smetana',
  alcohol: 'alkohol',
  spicy: 'ostré',
  bloating: 'nadýmavé',
};

/** What the server is content with is not sure when it does not know all that was eaten (`isPartial`), so it does not calm. */
const surely = (level, isPartial) => (isPartial && level === 'ok' ? 'careful' : level);

/** Nothing speaks against it, only nobody has said whether it is fried and so on. */
export const isOnlyAsking = ({ causes }) => causes.length === 1 && causes[0] === 'unknown_flags';

/** What is said at the food: it is not to blame for what was eaten before it. */
const own = (verdict) => verdict.alone ?? verdict;

const diaryWord = ({ verdict }) => DIARY[verdict.said] ?? BY_LEVEL[own(verdict).level];

/** Their names; none when nobody knows them (null), which only the verdict says. */
export const flagNames = (flags) => (flags ?? []).map((flag) => FLAGS[flag]).filter(Boolean);
const flagWords = (flags) => flagNames(flags).map((name) => `, ${name}`).join('');

const short = (level, word, rest) => h('span', { class: `verdict short ${level}` }, icon(level === 'asking' ? 'ask' : level),
  h('span', {}, h('strong', {}, word), rest));

/** Was it all right, or did the fat fit, only for what the server knows of that day? What the food is by itself does not depend on the rest. */
const isUnsure = ({ verdict }, isPartial) => isPartial && !verdict.alone && (verdict.level === 'ok' || isOnlyAsking(verdict));

/** One line for the day: the grams stand next to it. */
export const shortVerdict = (entry, isPartial = false) => (isUnsure(entry, isPartial) ? short('careful', UNSURE, ', něco se nepočítá')
  : isOnlyAsking(own(entry.verdict)) ? short('asking', diaryWord(entry), `, ${CAUSES.unknown_flags}`)
  : short(own(entry.verdict).level, diaryWord(entry), flagWords(entry.flags)));

/** In a few words, when neither the part that fits nor the flags say it. */
const CAUSES = { meal: 'dost\u00a0tuku', meal_so_far: 'dost\u00a0tuku s\u00a0tím, co\u00a0už\u00a0bylo', day: 'na\u00a0dnešek moc\u00a0tuku', incomplete: 'něco v\u00a0tom není započítané', unknown_flags: 'zkontroluj, jestli to\u00a0není smažené nebo ostré', doubt: 'hodnoty jsou nejisté' };
const why = ({ level, causes, portion }, flags) => shortFitting(portion) || flagWords(flags)
  || (level !== 'ok' && causes.map((cause) => CAUSES[cause]).filter(Boolean).slice(0, 1).map((text) => `, ${text}`).join('')) || '';

/** One line for a menu: how much of it would fit, unless something is not counted, or what else is wrong. */
export function shortAdvice({ verdict, flags }, isPartial = false) {
  const level = surely(verdict.level, isPartial);
  return short(level, ADVICE[level], why(isPartial ? { ...verdict, portion: null } : verdict, flags) || (level !== verdict.level && ', něco se nepočítá'));
}
/** The same for a meal that was chosen because all of it fits: one thought, not two against each other. */
export const fittingAdvice = ({ verdict, flags }) => short(verdict.level, 'Vejde se', why(verdict, flags).replace(/^, /, ', jen pozor: '));
/**
 * When nothing is left all of a menu is too much, so only what a dish is by
 * itself is said; null when there is nothing against it.
 */
export function byItself({ verdict, flags }) {
  if (verdict.too_fat) return short('avoid', TOO_FAT, flagWords(flags));
  if (flags === null) return short('asking', UNSURE, `, ${CAUSES.unknown_flags}`);
  return flags.length > 0 ? short('careful', UNGENTLE, flagWords(flags)) : null;
}
/** The answer in one sentence, for a screen reader. */
export const saidAdvice = ({ verdict }, isPartial = false) => (surely(verdict.level, isPartial) === verdict.level ? `${ADVICE[verdict.level]}. ${whole(verdict.reason)}` : `${ADVICE.careful}, něco se nepočítá.`);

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

/** The word and the whole reason. With `isMore` more of the food was eaten than the server knows, so its numbers are too low. */
export function fullVerdict(entry, limits, { isPartial = false, isMore = false } = {}) {
  const { verdict } = entry;
  if (isMore && own(verdict).level === 'avoid') return h('p', { class: 'verdict avoid' }, icon('avoid'), h('span', {}, h('strong', {}, `${diaryWord(entry)}.`)));
  if (isMore || isUnsure(entry, isPartial)) return h('p', { class: 'verdict careful' }, icon('careful'), h('span', {}, h('strong', {}, `${UNSURE}.`)));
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
export function advice({ verdict }, isPartial = false) {
  const level = surely(verdict.level, isPartial);
  // Why it would be all right holds only for what the server knows.
  return inLarge({ level }, ADVICE[level], level === verdict.level && reasonOf(verdict));
}
const fatIn = ({ fat, fat_high: high }, limit) => `${high > fat ? 'až\u00a0' : ''}${grams(high, limit)} tuku`;
/**
 * What the phone says by itself before the server can judge it, by `atOnce` of
 * fitting.js: about the fat and the known `flags`, null when nobody knows them.
 */
export function adviceAtOnce({ level, isOver, left, all }, eaten, limits, flags) {
  if (level === 'ok' && !flags?.length) return askingAdvice();
  const reasons = [
    isOver ? `Je v\u00a0tom ${fatIn(eaten, left)}, ${left > 0 ? `vejde se nejvýš ${gramsLeft(left)}` : 'už se nevejde nic'}.`
      : level !== 'ok' && `${all ? 'S\u00a0tím, co už bylo, je to' : 'Je v\u00a0tom'} ${fatIn(all ?? eaten, limits.meal)} z\u00a0${grams(limits.meal)} na jídlo.`,
    flags?.length > 0 && `Pozor: ${flagNames(flags).join(', ')}.`,
  ];
  const worst = level === 'ok' ? 'careful' : level;
  return inLarge({ level: worst }, ADVICE[worst], reasons.filter(Boolean).join(' '));
}
/** The same for the button: why not, in a few words, null when nothing speaks against it. */
export function againstAtOnce({ level, isOver, left, all }, eaten, limits, flags) {
  if (isOver) return fatIn(eaten, left);
  if (level !== 'ok') return `${all ? 'celkem ' : ''}${fatIn(all ?? eaten, limits.meal)}`;
  return flags?.length > 0 ? flagNames(flags).join(', ') : null;
}
/** The same place once the dish was eaten. */
export const eatenAdvice = (dish, limits, isPartial = false) => (isUnsure(dish, isPartial) ? inLarge({ level: 'careful' }, UNSURE, null) : inLarge(own(dish.verdict), diaryWord(dish),
  [reasonOf(own(dish.verdict)), dish.verdict.alone && overBefore(dish.verdict, limits)].filter(Boolean).join(' ')));

/** Then it is not a warning: what is true, and the question belongs under it. */
export const askingAdvice = (isPartial = false) => (isPartial ? inLarge({ level: 'careful' }, ADVICE.careful, null)
  : h('div', { class: 'advice asking' }, h('p', { class: 'advice-word' }, h('strong', {}, FITS))));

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
/**
 * Which limits food goes over, by `overLimits` of fitting.js, in the words that the server will have for it in the
 * diary (Findings in diet.rs). With `isPartly` something in it is in no sum.
 */
export function overWords({ food, meal, day }, limits, isPartly = false) {
  const most = ({ fat, fat_high: high }) => (high > fat ? 'až ' : '');
  const reason = [
    meal && `${meal.kind ? `s tím, co už bylo ${forMeal(meal.kind)}, ` : ''}${most(meal)}${number(meal.fat_high)} g tuku, limit na jídlo je ${number(limits.meal)} g`,
    day && `${day.isFirst ? '' : 's tím, co už ten den bylo, je to '}${most(food)}${number(day.fat_high)} g tuku, limit na den je ${number(limits.day)} g`,
  ].filter(Boolean).join('; ');
  return whole(`${reason[0].toUpperCase()}${reason.slice(1)}.${isPartly ? ' Hodnoty nejsou úplné, tuku může být víc.' : ''}`);
}
/**
 * What the diary will say of food that is not to blame, {food, before, isNear} by `overLimits`: about it by itself
 * (Alone in diet.rs) and that the meal was over the limit before. `flags` are null when nobody knows them.
 */
export function blamelessVerdict({ food, before, isNear }, limits, flags) {
  const names = flagNames(Object.keys(FLAGS).filter((flag) => flags?.includes(flag)));
  const fat = (word) => `${food.fat_high > food.fat ? word : ''}${number(food.fat_high)} g tuku`;
  const reason = [isNear && `${fat('až ')} z ${number(limits.meal)} g na jídlo`, names.join(', ')].filter(Boolean).join('; ')
    || (flags === null ? 'zkontroluj, jestli to není smažené nebo ostré' : fat('nejvýš '));
  const causes = [isNear && 'meal', flags === null && 'unknown_flags', names.length > 0 && 'flags'].filter(Boolean);
  const alone = { level: causes.length > 0 ? 'careful' : 'ok', reason: `${reason[0].toUpperCase()}${reason.slice(1)}.`, causes };
  const said = isNear ? 'edge' : names.length > 0 ? 'ungentle' : flags === null ? 'unsure' : 'fine_alone';
  return fullVerdict({ verdict: { alone, said, meal_so_far: before } }, limits);
}
/** The same next to the button, where there is no room for numbers. */
export const OVER = 'Tuk je nad\u00a0limitem';
/** Which limit has nothing left, `diet` is of the query. */
export const nothingLeft = ({ limit }, { now: { meal } }) => (limit === 'day' ? 'Dnešní limit je vyčerpaný.' : `Limit ${onMeal(meal)} je vyčerpaný.`);
/** "K večeři" */
export const toMeal = (meal) => TO_MEAL[meal][0].toUpperCase() + TO_MEAL[meal].slice(1);
const withoutValues = (count) => (count === 1 ? 'je zapsané i\u00a0jídlo' : `${count < 5 ? 'jsou zapsaná' : 'je zapsáno'} i\u00a0${plural(count, '', 'jídla', 'jídel')}`);
/**
 * "Na svačinu zbývá 12 g." of `diet` as in a query; null when it would say
 * nothing, because the meal has only begun and the day leaves it all. With
 * `isBound` a meal of the day is not counted at all.
 */
export function leftNow({ limits, meal_so_far: { missing }, now }, isBound = false) {
  // An answer kept by an older version does not have it.
  if (!now) return null;
  const { meal, left } = now;
  const on = onMeal(meal);
  const start = on[0].toUpperCase() + on.slice(1);
  return [
    left < limits.meal && (left > 0 ? `${start} zbývá ${(missing > 0 || isBound) && left >= 1 ? 'nejvýš ' : ''}${gramsLeft(left)}.` : `${start} už nezbývá nic.`),
    missing > 0 && `${toMeal(meal)} ${withoutValues(missing)} bez úplných hodnot.`,
  ].filter(Boolean).join(' ') || null;
}
/**
 * What was eaten at the same meal before, null when nothing or when the
 * verdict says it. Only the number: what it means for the food says the verdict.
 * With `isUncounted` something of that meal is in no sum, so it is not the most.
 */
export function mealSoFar({ meal_so_far: before, alone, causes }, isUncounted = false) {
  if (!before) return null;
  // The verdict has its sum then.
  const isSaid = Boolean(alone) || causes.includes('meal_so_far');
  const { meal, fat_high: high, missing } = before;
  const start = toMeal(meal);
  return [
    high > 0 && !isSaid && `${start} už bylo ${high < 1 || missing > 0 || isUncounted ? '' : 'nejvýš '}${grams(high)} tuku${isUncounted ? ' a\u00a0něco se nepočítá' : ''}.`,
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
