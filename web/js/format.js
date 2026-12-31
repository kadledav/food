// Czech wording of numbers, days and counts.

const NBSP = '\u00a0';
const decimal = new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: 1 });
const whole = new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: 0 });

export const number = (value) => decimal.format(value);
export const kcal = (value) => `${whole.format(value)}${NBSP}kcal`;
const KJ_IN_KCAL = 4.184;
export const kilojoules = (kilocalories) => `${whole.format(kilocalories * KJ_IN_KCAL)}${NBSP}kJ`;
const hundredths = new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: 2 });
/** "12 g", "3,2 g": as fine as a label is, with `digits` 2 also "0,45 g". */
export function finely(value, digits = 1) {
  const least = 10 ** -digits;
  if (value > 0 && value < least) return `do${NBSP}${hundredths.format(least)}${NBSP}g`;
  // Rounded first, so that 9.96 is "10" and 0.996 is "1".
  const near = Math.round(value / least) * least;
  return `${near >= 10 ? whole.format(value) : near >= 1 ? decimal.format(value) : hundredths.format(near)}${NBSP}g`;
}

// What was eaten is an estimate, so it is shown in whole grams. A limit is a
// chosen number and keeps its decimals. Sums are made of exact values.
// The server says the same numbers in the sentences for shortcuts, by the same
// rules in src/whole_grams.rs: change both or none.

const twoPlaces = new Intl.NumberFormat('cs-CZ', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
/** From millionths of a dollar: "1,20 $", and never a zero for something that did cost. */
export function dollars(millionths) {
  if (millionths === 0) return `0${NBSP}$`;
  return millionths < 10_000 ? `méně než 0,01${NBSP}$` : `${twoPlaces.format(millionths / 1_000_000)}${NBSP}$`;
}
const tenths = new Intl.NumberFormat('cs-CZ', { minimumFractionDigits: 1, maximumFractionDigits: 1 });
/** The price of one answer: "0,07 centu", "1,4 centu". */
export function cents(millionths) {
  const amount = millionths / 10_000;
  return `${(amount < 0.1 ? twoPlaces : tenths).format(amount)}${NBSP}centu`;
}
/** "84 MB", "1,2 GB" */
export function megabytes(bytes) {
  if (bytes < 1_000_000) return `méně než${NBSP}1${NBSP}MB`;
  return bytes < 1_000_000_000 ? `${whole.format(bytes / 1_000_000)}${NBSP}MB` : `${decimal.format(bytes / 1_000_000_000)}${NBSP}GB`;
}

export const kilograms = (value) => `${decimal.format(value)}${NBSP}kg`;
export const centimetres = (value) => `${decimal.format(value)}${NBSP}cm`;
/** Whole grams that stay on the side of the limit where the value is. */
function rounded(value, limit) {
  const near = Math.round(value);
  if (limit != null && value > limit && near <= limit) return Math.ceil(value);
  if (limit != null && value <= limit && near > limit) return Math.floor(value);
  return near;
}
const tiny = (value) => value > 0 && value < 1;

/**
 * "ze 7", "z 5 dnů": `shown` is a number or a text that begins with one. The
 * first word of the number decides: ze dvou, tří, čtyř, šesti, sedmi, also
 * with -náct, -cet and -set, and ze sta.
 */
export function outOf(shown) {
  let first = parseInt(String(shown).replace(/\s/g, ''), 10);
  if (first === 1000 || Math.floor(first / 1000) === 1) first = 0;
  while (first >= 1000) first = Math.floor(first / 1000);
  const isHundred = first >= 100 && first < 200;
  const word = first >= 100 ? Math.floor(first / 100) : first >= 20 ? Math.floor(first / 10) : first % 10;
  return `${isHundred || [2, 3, 4, 6, 7].includes(word) ? 'ze' : 'z'}${NBSP}${shown}`;
}

/** "v 5", "ve 4": ve dvou, třech, čtyřech, dvanácti, dvaceti. */
export function inCount(count) {
  const first = count >= 20 ? Math.floor(count / 10) : count % 10;
  return `${first >= 2 && first <= 4 ? 've' : 'v'}${NBSP}${count}`;
}

/** "9 g". `limit` is the one that the value is compared with nearby. */
export const grams = (value, limit) => (tiny(value) ? `do${NBSP}1${NBSP}g` : `${whole.format(rounded(value, limit))}${NBSP}g`);
/** How much of a food or a drink it is: `grams` of a drink may be millilitres. */
export const measure = ({ grams: value, unit }) => (unit === 'ml' ? `${whole.format(value)}${NBSP}ml` : grams(value));
/** "ve 100 g" */
export const inHundred = (unit) => `ve${NBSP}100${NBSP}${unit === 'ml' ? 'ml' : 'g'}`;
/** "41 z 50 g" */
export const gramsOf = (value, limit) => `${tiny(value) ? `méně než${NBSP}1` : whole.format(rounded(value, limit))} ${outOf(number(limit))}${NBSP}g`;
/** What is left: a half goes down, as the eaten half next to it goes up. */
export const gramsLeft = (value) => grams(value < 1 ? value : Math.ceil(value - 0.5));
/** "4 až 6 g", or one number when both look the same. */
export function range(low, high, limit) {
  const [from, to] = [rounded(low, limit), rounded(high, limit)];
  if (tiny(high) || from >= to) return grams(high, limit);
  return low < 1 ? `do${NBSP}${grams(high, limit)}` : `${whole.format(from)} až ${grams(high, limit)}`;
}
/** How much still fits, as people measure: rounded down to tens, under a hundred to fives, never up. */
export function roundedDown(amount) {
  const step = amount >= 100 ? 10 : 5;
  return amount < step ? amount : Math.floor(amount / step) * step;
}
/** A sentence of the server with its estimates in whole grams, limits as they are. */
export const roundedReason = (text) => text.replace(
  /(?:(až|asi|nejvýš|limit) )?(\d+(?:,\d+)?) g( tuku(?:(?:, limit na (?:jídlo|den) je| z) (\d+(?:,\d+)?) g)?)?/gi,
  (match, word, value, rest, limit, offset) => {
    // Known values have no word before them.
    if (word ? word.toLowerCase() === 'limit' : !rest) return match;
    const amount = parsed(value);
    // Under a gram the word says it all: "do 1 g".
    if (!word && tiny(amount)) return `${offset === 0 ? 'Do' : 'do'} 1 g${rest}`;
    const shown = tiny(amount) ? 1 : rounded(amount, limit && parsed(limit));
    return `${word ? `${word} ` : ''}${shown} g${rest ?? ''}`;
  },
).replace(/\bz (\d+)/g, (_, count) => outOf(count));

/** A text as shown: a one-letter word does not end a line, "8 g" and "3 %" stay together. */
export const tied = (text) => text
  .replace(/(^|[\s(„])([aikosuvz]) +/gi, `$1$2${NBSP}`)
  .replace(/(\d) (?=g\b|%)/g, `$1${NBSP}`);

/** A name inside a sentence: it is quoted and never declined. */
export const named = (name) => `„${tied(name)}“`;

/** The digits of a barcode in the groups in which they are printed under the bars. */
export const printed = (code) => (code.length === 13 ? [code.slice(0, 1), code.slice(1, 7), code.slice(7)] : [code.slice(0, 4), code.slice(4)]).join(' ');

const TITLE_CHARS = 70;
/** A long note where a name belongs. */
export function brief(text) {
  if (text.length <= TITLE_CHARS) return text;
  const cut = text.slice(0, TITLE_CHARS);
  return `${(/^.{20,}(?=\s)/s.exec(cut)?.[0] ?? cut).trimEnd()}…`;
}

/** Picks the form for 1, for 2 to 4 and for the rest. */
export function plural(count, one, few, many) {
  if (count === 1) return `${count}${NBSP}${one}`;
  return `${count}${NBSP}${count >= 2 && count <= 4 ? few : many}`;
}

/** "jedno, druhé a třetí" */
export const listed = (words) => words.join(', ').replace(/, ([^,]*)$/, ' a $1');

/** "2 jídla a 1 dotaz", empty when there is nothing. */
export const unsentWords = ({ meals, questions, scans, weights, others }) => listed([
  meals > 0 && plural(meals, 'jídlo', 'jídla', 'jídel'),
  questions > 0 && plural(questions, 'dotaz', 'dotazy', 'dotazů'),
  scans > 0 && plural(scans, 'načtený kód', 'načtené kódy', 'načtených kódů'),
  weights > 0 && plural(weights, 'vážení', 'vážení', 'vážení'),
  others > 0 && (meals + questions + scans + weights > 0 ? plural(others, 'jiný zápis', 'jiné zápisy', 'jiných zápisů') : plural(others, 'zápis', 'zápisy', 'zápisů')),
].filter(Boolean));

/** How people say the units of the fields, right behind a number. */
const SAID = {
  g: /^(.*\d)(?:g|gram(?:y|ů|u)?)$/i,
  ml: /^(.*\d)(?:ml|mililitr(?:y|ů|u)?)$/i,
  kg: /^(.*\d)(?:kg|kil[oa]?|kilogram(?:y|ů|u)?)$/i,
  cm: /^(.*\d)(?:cm|centimetr(?:y|ů|u)?)$/i,
  kcal: /^(.*\d)kcal$/i,
  portions: /^(.*\d)porc(?:e|i|í)$/i,
  pieces: /^(.*\d)(?:ks|kus(?:y|ů|u)?)$/i,
};
/** What a person typed: "27,5" as well as "27.5", with a `unit` also "27,5 kg". NaN when it is no number. */
export function parsed(text, unit = null) {
  const bare = text.replace(/\s/g, '');
  const digits = unit === null ? bare : bare.replace(SAID[unit], '$1');
  return digits === '' ? NaN : Number(digits.replace(',', '.'));
}
const ungrouped = [1, 2].map((digits) => new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: digits, useGrouping: false }));
/** A number as it would be typed, with one decimal or two. */
export const typed = (value, digits = 1) => ungrouped[digits - 1].format(value);

/** Days travel as "2026-12-23"; UTC keeps them from shifting. */
const parse = (iso) => new Date(`${iso}T00:00:00Z`);
const part = (options) => {
  const format = new Intl.DateTimeFormat('cs-CZ', { ...options, timeZone: 'UTC' });
  return (iso) => format.format(parse(iso));
};
export const shortWeekday = part({ weekday: 'short' });
/** "23. 12.", with the year when it is another one. */
export const shortDay = (iso) => part({ day: 'numeric', month: 'numeric', ...(iso.slice(0, 4) !== now().date.slice(0, 4) && { year: 'numeric' }) })(iso);
const unbroken = (text) => text.replaceAll(' ', NBSP);
const anyDay = part({ day: 'numeric', month: 'numeric' });
/** "23. 12." whatever the year is, for a chart. */
export const dayMonth = (iso) => unbroken(anyDay(iso));
/** "18. 12. až 24. 12." */
export const period = (from, to) => [from, to].map((iso) => unbroken(shortDay(iso))).join(' až ');
/** "po 14. 12. až ne 20. 12.": tells a week of the calendar from the last seven days. */
export const periodOfWeek = (from, to) => [from, to].map((iso) => unbroken(`${shortWeekday(iso)} ${shortDay(iso)}`)).join(' až ');
/** "23. 12. 2026", for what leaves the app. */
export const fullDay = part({ day: 'numeric', month: 'numeric', year: 'numeric' });
/** Monday is 1, Sunday 7. */
export const weekdayNumber = (iso) => parse(iso).getUTCDay() || 7;
export const dayOfMonth = (iso) => String(parse(iso).getUTCDate());
/** "květen 2026" */
export const monthName = part({ month: 'long', year: 'numeric' });
/** "Květen", with the year when it is another one. */
export function longMonth(iso) {
  const text = iso.slice(0, 4) === now().date.slice(0, 4) ? part({ month: 'long' })(iso) : monthName(iso);
  return text[0].toUpperCase() + text.slice(1);
}
const weekdayOf = part({ weekday: 'long' });
const thisYear = part({ weekday: 'long', day: 'numeric', month: 'long' });
const anyYear = part({ weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' });
/** "středa 23. prosince", with the year when it is another one. */
export const longDay = (iso) => (iso.slice(0, 4) === now().date.slice(0, 4) ? thisYear : anyYear)(iso);

export function addDays(iso, days) {
  const date = parse(iso);
  date.setUTCDate(date.getUTCDate() + days);
  return date.toISOString().slice(0, 10);
}

export function dayName(iso, today) {
  if (iso === today) return 'Dnes';
  if (iso === addDays(today, -1)) return 'Včera';
  if (iso === addDays(today, 1)) return 'Zítra';
  const text = longDay(iso);
  return text[0].toUpperCase() + text.slice(1);
}

/** The same as a heading, short enough for one line: "Neděle 20. 12.". */
export function dayTitle(iso, today) {
  if (Math.abs(parse(iso) - parse(today)) <= 86_400_000) return dayName(iso, today);
  const text = weekdayOf(iso);
  return `${text[0].toUpperCase()}${text.slice(1)} ${(iso.slice(0, 4) === today.slice(0, 4) ? shortDay : fullDay)(iso).replaceAll(' ', NBSP)}`;
}

/** Where something was written: "na dnešek", "na středu 23. prosince". */
export function onDay(iso, today) {
  if (iso === today) return 'na dnešek';
  if (iso === addDays(today, -1)) return 'na včerejšek';
  if (iso === addDays(today, 1)) return 'na zítřek';
  // Středa, sobota and neděle change after "na", the others do not.
  return `na${NBSP}${longDay(iso).replace(/^(střed|sobot)a/, '$1u').replace(/^neděle/, 'neděli')}`;
}

const two = (value) => String(value).padStart(2, '0');
/** The day and the time by the clock of the phone. */
export function momentOf(milliseconds) {
  const date = new Date(milliseconds);
  return {
    date: `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`,
    time: `${two(date.getHours())}:${two(date.getMinutes())}`,
  };
}
export const now = () => momentOf(Date.now());
/** "od 24. 12. 2026" */
export const sinceWords = (seconds) => `od\u00a0${fullDay(momentOf(seconds * 1000).date).replaceAll(' ', '\u00a0')}`;
/** "07:05" as people write it. */
export const clock = (time) => time.replace(/^0/, '');
/** "dnes 12:40" */
export const said = ({ date, time }, today) => `${dayName(date, today).toLowerCase()} ${clock(time)}`;

export const MEALS = [
  ['breakfast', 'Snídaně'],
  ['morning_snack', 'Dopolední svačina'],
  ['lunch', 'Oběd'],
  ['afternoon_snack', 'Odpolední svačina'],
  ['dinner', 'Večeře'],
  ['late_snack', 'Pozdní svačina'],
];
export const mealName = (meal) => MEALS.find(([key]) => key === meal)?.[1] ?? '';
