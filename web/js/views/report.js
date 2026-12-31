// "Pro lékaře": the diary of a period on white paper, to print or to save as a
// PDF from the phone. The paper says only what was written down.

import { ApiError, LoginNeeded, OtherUser, report } from '../api.js';
import { fill, h } from '../dom.js';
import { field } from '../form.js';
import { addDays, centimetres, clock, fullDay, grams, kcal, kilograms, number, outOf, plural, shortDay } from '../format.js';
import { doubtedFat, status } from '../parts.js';
import { telling } from '../refresh.js';
import { strengthName } from '../troubles.js';
import { flagNames } from '../verdict.js';
import { nourishmentPart } from './nourishment.js';
import { patternWords } from './patterns.js';

const MOST_DAYS = 92;
const PERIODS = [[30, 'Měsíc'], [90, 'Tři měsíce']];

const tight = (text) => text.replaceAll(' ', '\u00a0');
const between = (from, to) => `${tight(fullDay(from))} až ${tight(fullDay(to))}`;
const daysOf = (from, to) => Math.round((Date.parse(to) - Date.parse(from)) / 86_400_000) + 1;
const signed = (kg) => `${kg > 0 ? '+' : kg < 0 ? '−' : ''}${kilograms(Math.abs(kg))}`;

const writtenWords = ({ days, written, complete }) => `Zapsáno ${written} ${outOf(plural(days, 'dne', 'dnů', 'dnů'))}, z\u00a0toho celých ${complete}.`;
/** How the numbers came to be. */
const diaryPart = ({ diary: { missing, from_packages: packages } }) => h('section', {}, h('h3', {}, 'Zápisy'),
  missing > 0 && h('p', {}, `Bez hodnot nebo jen s\u00a0částí: ${plural(missing, 'jídlo', 'jídla', 'jídel')}. V\u00a0součtech chybí, co se neví.`),
  h('p', { class: 'fine' }, `Hodnoty jsou odhad z\u00a0fotek a\u00a0popisů, ne měření.${packages ? ' U\u00a0části jídel jsou z\u00a0obalů výrobků.' : ''} Do průměrů se počítají jen celé dny: ty, kde jsou zapsaná aspoň dvě hlavní jídla (snídaně, oběd, večeře) a\u00a0všechno má hodnoty.`));

/** The upper estimate where a limit is watched, as everywhere in the app. */
const fatOf = (one, limited) => (limited ? one.fat_high : one.fat);

/** What stands at a day that no average counts. */
const PARTLY = '\u00a0*';
const NOT_OVER = '\u00a0**';
/** The averages count it, but something is likely missing. */
const LOW = '\u00a0***';
const markOf = ({ finished, complete, low }) => (!finished ? NOT_OVER : !complete ? PARTLY : low ? LOW : '');

/** The three things that a doctor asks about first, and how much stands behind them. */
function summaryPart({ from, to, diary, troubles, patterns, limits, fat, weight }) {
  const limited = Boolean(limits);
  const count = patterns?.troubles ?? troubles?.length;
  const complete = diary?.complete ?? 0;
  const { limit, over, partly_over: partly, average } = fat ?? {};
  const above = `nad ${limited ? 'limitem' : 'cílem'}`;
  const partlyWords = partly > 0 && `${plural(partly, 'neúplný den', 'neúplné dny', 'neúplných dnů')}`;
  const line = (name, text) => h('p', {}, h('strong', {}, `${name}: `), text);
  const [first, last] = [weight?.points[0], weight?.points.at(-1)];
  return h('section', {}, h('h3', {}, 'Souhrn'),
    troubles && line('Potíže', count > 0 ? `${count}krát za ${plural(daysOf(from, to), 'den', 'dny', 'dnů')}.` : 'v\u00a0tomhle období žádné zapsané nejsou.'),
    fat && line('Tuk', average == null ? `průměr nejde říct, žádný den není zapsaný celý.${partlyWords ? ` Už podle zapsaného ${above} ${partlyWords}.` : ''}`
      : [`průměr celých dnů ${grams(average)}`, limit != null && `${limited ? 'limit' : 'cíl'} ${grams(limit)}`,
        over != null && complete > 0 && `${above} ${over} ${outOf(plural(complete, 'celého dne', 'celých dnů', 'celých dnů'))}${partlyWords ? ` a\u00a0k\u00a0tomu ${partlyWords}` : ''}`].filter(Boolean).join(', ').concat('.')),
    first && line('Váha', weight.change != null ? `vyhlazená od ${kilograms(first.trend)} do ${kilograms(last.trend)}, změna ${signed(weight.change)}.` : `jediné vážení, ${kilograms(last.kg)}.`),
    diary && h('p', { class: 'fine' }, `${writtenWords(diary)} Hodnoty jsou odhad${limited ? ', u\u00a0tuku horní' : ''}.`));
}

function fatPart({ limits, fat: { limit, days = [] } }) {
  const limited = Boolean(limits);
  return days.length > 0 && h('section', {}, h('h3', {}, 'Tuk po dnech'),
    limited && h('p', {}, `Limit ${number(limits.day)}\u00a0g na den a\u00a0${number(limits.meal)}\u00a0g na jídlo. Uvedený je horní odhad.`),
    !limited && limit != null && h('p', {}, `Cíl ${number(limit)}\u00a0g na den. Uvedený je pravděpodobný odhad.`),
    h('ul', { class: 'paper-days' }, days.map((one) => h('li', {},
      h('span', {}, tight(shortDay(one.date))),
      // Zeros of a day without any values are not known to be true.
      one.kcal > 0 || one.fat_high > 0 || one.complete
        ? [h('span', {}, `${grams(fatOf(one, limited), limit)}${markOf(one)}`), h('span', {}, kcal(one.kcal))]
        : h('span', {}, `bez hodnot${markOf(one)}`)))),
    days.some((one) => markOf(one) === PARTLY) && h('p', { class: 'fine' }, '* Neúplný den, skutečné hodnoty jsou nejspíš vyšší.'),
    days.some((one) => markOf(one) === NOT_OVER) && h('p', { class: 'fine' }, '** Dnešek ještě neskončil.'),
    days.some((one) => markOf(one) === LOW) && h('p', { class: 'fine' }, '*** Velmi málo energie, možná není zapsané všechno.'));
}

const weightPart = ({ weight: { points } }) => points.length > 0 && h('section', {}, h('h3', {}, 'Váha po dnech'),
  h('ul', { class: 'paper-days weights' }, points.map(({ date, kg }) => h('li', {}, h('span', {}, tight(shortDay(date))), h('span', {}, kilograms(kg))))));

const waistPart = ({ waist }) => waist?.length > 0 && h('section', {}, h('h3', {}, 'Pas po dnech'),
  h('ul', { class: 'paper-days weights' }, waist.map(({ date, cm }) => h('li', {}, h('span', {}, tight(shortDay(date))), h('span', {}, centimetres(cm))))));

/** Of a food whose package may be wrong both numbers: the upper one alone would look like the truth. */
const mealWords = ({ title, fat, fat_high: high, flags, doubted, incomplete }, limited) => [title, `${incomplete ? 'nejméně ' : ''}${doubted ? doubtedFat({ fat, fat_high: high }) : grams(limited ? high : fat)} tuku`, ...flagNames(flags)].join(', ');

const afterWords = (hours) => (hours === 0 ? 'hned po jídle' : `${number(hours)}\u00a0h po jídle`);

function troublesPart({ troubles, patterns, limits }) {
  const limited = Boolean(limits);
  return troubles.length > 0 && h('section', {}, h('h3', {}, 'Potíže'),
    h('ul', { class: 'paper-list' }, troubles.map(({ entry_id: marked, date, time, strength, hours, note, meals }) => h('li', {},
      h('p', {}, h('strong', {}, `${tight(shortDay(date))} ${clock(time)}`),
        [strengthName(strength) && `síla: ${strengthName(strength)}`, hours !== null && afterWords(hours), note].filter(Boolean).map((text) => `, ${text}`).join('')),
      meals.length > 0
        ? h('p', { class: 'fine' }, `${marked === null ? 'Šest hodin předtím' : 'Po jídle'}: ${meals.map((meal) => `${marked === null ? `${clock(meal.time)} ` : ''}${mealWords(meal, limited)}`).join('; ')}`)
        : h('p', { class: 'fine' }, 'Šest hodin předtím není nic zapsané.')))),
    patterns?.troubles > troubles.length && h('p', { class: 'fine' }, `Vypsaných je prvních ${troubles.length} ${outOf(patterns.troubles)}.`));
}

const fattiestPart = ({ fattiest, limits }) => fattiest.length > 0 && h('section', {}, h('h3', {}, 'Jídla s nejvíc tuku'),
  h('ul', { class: 'paper-list' }, fattiest.map(({ trouble, date, ...meal }) => h('li', {},
    h('p', {}, h('strong', {}, `${tight(shortDay(date))} `), mealWords(meal, Boolean(limits)), trouble && ', potom potíže')))));

const paper = (data) => h('article', { class: 'paper' },
  h('h2', {}, 'Jídelníček a potíže'),
  h('p', {}, between(data.from, data.to)),
  // The app knows no name; on paper a doctor has more patients.
  h('p', { class: 'by-hand' }, 'Jméno:'),
  !data.diary?.written && !data.troubles?.length && !data.weight?.points.length && !data.waist?.length
    ? h('p', {}, 'V\u00a0tomhle období není nic zapsané.')
    : [
      // What the server leaves out of a thin diary is not on the paper.
      summaryPart(data), data.troubles && troublesPart(data),
      data.patterns && data.troubles?.length > 0 && h('section', {}, h('h3', {}, 'Co se opakuje před potížemi'), patternWords(data.patterns, { numbers: true })),
      data.fattiest && fattiestPart(data), data.fat && fatPart(data), nourishmentPart(data), data.weight && weightPart(data), waistPart(data), data.diary && diaryPart(data),
    ]);

/** The name of the page becomes the name of the PDF. */
function nameFor(signal) {
  const usual = document.title;
  signal.addEventListener('abort', () => { document.title = usual; });
  return (name) => { document.title = name ?? usual; };
}

export function doctorReport({ session, signal }) {
  const { today } = session();
  const day = (id, value) => h('input', { type: 'date', id, value, min: '2000-01-01', max: today });
  const from = day('report-from', addDays(today, 1 - PERIODS[0][0]));
  const to = day('report-to', today);
  const periods = h('div', { class: 'choices', role: 'group', 'aria-label': 'Období' });
  const said = h('div', { role: 'status' });
  const sheetOfPaper = h('div', {});
  const print = h('button', { type: 'button', class: 'primary', hidden: true, onclick: () => window.print() }, 'Vytisknout nebo uložit PDF');
  const rename = nameFor(signal);
  let asked = 0;

  const drawPeriods = () => fill(periods, PERIODS.map(([days, label]) => h('button', {
    type: 'button', class: 'chip', 'data-focus': `report-${days}`,
    'aria-pressed': String(to.value === today && from.value === addDays(today, 1 - days)),
    onclick: () => {
      from.value = addDays(today, 1 - days);
      to.value = today;
      return load();
    },
  }, label)));

  const load = telling(async () => {
    const turn = ++asked;
    drawPeriods();
    // A paper of another period must not be printed by mistake.
    fill(sheetOfPaper);
    print.hidden = true;
    rename(null);
    const [first, last] = [from.value, to.value];
    if (!first || !last || first > last) return fill(said, h('p', { class: 'error' }, 'Zvol první a poslední den, první musí být dřív.'));
    if (daysOf(first, last) > MOST_DAYS) return fill(said, h('p', { class: 'error' }, `Najednou jde nejvýš ${MOST_DAYS} dní, tedy tři měsíce.`));
    fill(said, h('p', { class: 'hint loading' }, 'Načítá se…'));
    try {
      const data = await report(first, last);
      if (turn !== asked || signal.aborted) return;
      fill(said);
      fill(sheetOfPaper, paper(data));
      print.hidden = false;
      rename(`Jídelníček ${fullDay(first)} až ${fullDay(last)}`.replaceAll('\u00a0', ' '));
    } catch (problem) {
      if (!(problem instanceof ApiError) || problem instanceof LoginNeeded || problem instanceof OtherUser) throw problem;
      if (turn !== asked || signal.aborted) return;
      fill(said, status('missing', problem.unreachable ? 'Bez signálu zpráva nejde připravit.' : problem.message),
        h('div', { class: 'actions' }, h('button', { type: 'button', onclick: load }, 'Zkusit znovu')));
    }
  }, signal);

  from.addEventListener('change', load);
  to.addEventListener('change', load);
  load();
  return h('section', { class: 'plain-page report' },
    h('div', { class: 'plain-page-part not-printed' },
      h('h1', {}, 'Zpráva pro lékaře'),
      h('p', {}, 'Vyber období a zprávu si vytiskni, nebo ulož jako PDF. Nikam se sama neposílá.'),
      periods,
      h('div', { class: 'pair' }, field('Od', from), field('Do', to)),
      said, print,
      h('p', { class: 'hint' }, 'V iPhonu se PDF uloží přes tlačítko sdílení v okně tisku. Když se okno neotevře, otevři tuhle stránku v Safari a dej Sdílet, Tisk.')),
    sheetOfPaper,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/overview' }, 'Zpět na přehled')));
}
