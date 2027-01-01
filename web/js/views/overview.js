// "Přehled": averages of a week, a month or a quarter, one value of its days,
// the weight, where the energy and the fat came from. The numbers are the server's, here is only how to look at them.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import { columns, course } from '../chart.js';
import { remember, remembered } from '../device.js';
import { fill, h, icon } from '../dom.js';
import { addDays, dayName, dayOfMonth, kcal, kilograms, longDay, monthName, number, period, periodOfWeek, plural, shortDay, shortWeekday } from '../format.js';
import { isLosing, loadPerson, onDiet } from '../person.js';
import { eatenFat, status } from '../parts.js';
import { refreshing } from '../refresh.js';
import { queue } from '../queue.js';
import { standing } from '../standing.js';
import { steady, untouched } from '../touch.js';
import { againWords, askWeight, doubtfulWeights, dropWeight, resendWeight, unsentWeights } from '../weight.js';
import { averagesTable, energyFrom } from './averages.js';
import { keepingWords } from './keeping.js';
import { firstMeasure, isTold, measureOf, measurePicker } from './measures.js';
import { cannotGoLower, needProposal, needWords } from './need.js';
import { patternWords, strongest } from './patterns.js';
import { nourishmentCard, silentWords } from './nourishment.js';
import { fewWords, periodWords } from './period-words.js';
import { NOTHING_FINISHED, QUARTER, valueByWeeks } from './quarter.js';
import { varietyCard } from './variety.js';
import { waistPart } from './waist.js';
import { missingWords, strongerAdvice, weekSummary } from './week.js';

const PERIODS = [[7, 'Týden'], [30, 'Měsíc'], [QUARTER, 'Čtvrt roku']];
/** The same days as the last quarter. */
const WEIGHT_DAYS = QUARTER;
/** It is measured once a month or so. */
const WAIST_DAYS = 365;
/** Troubles do not come often, so it takes months to see something. */
const PATTERN_DAYS = 90;
/** With too many foods for patterns or fiber the rest of the page stands without them. */
const nothingWhenRefused = (problem) => {
  if (problem.status !== 422) throw problem;
  return null;
};
/** So many meals with the most fat are shown at first. */
const FIRST_SOURCES = 3;

const daysFrom = (from, count) => Array.from({ length: count }, (_, index) => addDays(from, index));

/** Of so many whole days are the averages of the balance. */
const COUNTS = { 3: 'Tři celé dny', 4: 'Čtyři celé dny', 5: 'Pět celých dní', 6: 'Šest celých dní', 7: 'Sedm celých dní' };
/** What the weight is now and where it goes, in one line. */
function weightLine(now) {
  const { trend, per_week: change } = now;
  const moved = change === null ? '' : Math.abs(change) < 0.05 ? ', za týden skoro beze změny' : `, za týden o\u00a0${kilograms(Math.abs(change))} ${change < 0 ? 'míň' : 'víc'}`;
  return h('p', {}, h('strong', {}, 'Váha '), `${kilograms(trend)}${moved}`);
}

/** What the last days were like; `low_days` is what matters more, with the advice `eatMore`, so it comes before the averages. `weight` is the present one, if any, `averages` the parts of their table, false of too few days, null when they stand elsewhere. */
function weekWords({ days, low_days: low, low_under: least }, eatMore, weight, averages) {
  const few = fewWords(days, 7);
  const stands = `${COUNTS[days]}, bez dneška.`;
  if (low > 0) {
    return [h('p', {}, `Už ${plural(low, 'den', 'dny', 'dní')} po sobě je zapsáno míň než ${kcal(least)}. ${missingWords(eatMore)}`), averages, averages !== null && h('p', { class: 'hint' }, few || stands)];
  }
  const now = weight && weightLine(weight);
  if (few) return [now, h('p', { class: 'hint' }, `${few} Celý je den, kdy jsou zapsaná aspoň dvě hlavní jídla, třeba oběd i\u00a0večeře, a\u00a0všechno má hodnoty.`)];
  return [averages, now, h('p', { class: 'hint' }, stands)];
}

/** Where the weight went in a period that is over, in words. */
function pastWeightWords({ points }) {
  if (points.length === 0) return h('p', { class: 'hint' }, 'V\u00a0tomhle období tu není žádné vážení.');
  if (points.length === 1) return h('p', {}, `V\u00a0tomhle období je jedno vážení, ${kilograms(points[0].kg)}.`);
  const [first, last] = [points[0].trend, points.at(-1).trend];
  const change = Math.abs(last - first);
  return h('p', {}, `Po vyhlazení výkyvů ${kilograms(first)} na začátku a\u00a0${kilograms(last)} na konci, ${change < 0.05 ? 'skoro beze změny' : `o\u00a0${kilograms(change)} ${last < first ? 'míň' : 'víc'}`}.`);
}

/** Where the weight is going, in words. */
function weightWords({ now, goal }, kept) {
  if (!now) return [h('p', { class: 'hint' }, 'Za poslední čtyři týdny tu není žádné vážení. Stačí jednou až dvakrát týdně.')];
  const { per_week: change } = now;
  const speed = change === null ? 'Změnu za týden ukáže pár dalších vážení.'
    : Math.abs(change) < 0.05 ? 'Za týden se skoro nemění.' : `Za týden ${change < 0 ? 'ubývá' : 'přibývá'} asi ${number(Math.abs(change))} kg.`;
  return [
    h('p', { class: 'weight-now' }, h('strong', {}, kilograms(now.trend)), h('span', {}, ' po vyhlazení výkyvů')),
    h('p', {}, speed),
    goal && h('p', {}, goal.estimate ? `Na ${kilograms(goal.kg)} to při stejném tempu vychází ${whenWords(goal.estimate)}.` : goal.reason?.message),
    kept && h('p', {}, `Držíš ${kilograms(kept.kg)}.`),
  ];
}
/** A wide range on purpose, so months are exact enough. */
function whenWords({ from, to }) {
  const [first, last] = [monthName(from), monthName(to)];
  if (first === last) return `asi na ${first}`;
  return `asi na období ${from.slice(0, 4) === to.slice(0, 4) ? first.replace(/ \d+$/, '') : first} až ${last}`;
}

/** An entry without values makes zeros, which are not known to be true. */
const isKnown = (one) => one !== undefined && (one.kcal > 0 || one.fat_high > 0 || one.missing === 0);

/** How to say one day in a line, by the `measure` that is shown. Of one that is not over everybody knows that there may be more. */
function dayWords(measure, statistics) {
  const [fat, energy] = ['fat', 'kcal'].map((name) => measureOf(name, statistics));
  const said = measure.name === 'kcal' ? [energy, fat] : [measure, energy];
  return (one) => [
    ...said.flatMap((each) => [each.words(one, each.aim && { ...each.aim, isOf: true }), each.isOver(one) && 'přes limit']),
    one.missing > 0 ? 'něco chybí' : one.finished && !one.complete && 'neúplný den',
  ].filter(Boolean).join(', ');
}

/** One kept by a version of the app that did not tell whole days apart is as if it was not there. A later one only does not say everything. */
const isEnough = ({ quarter, statistics }) => (quarter ? quarter.all.total !== undefined : !statistics || statistics.all !== undefined);
const rememberedPeriods = () => Object.fromEntries(Object.entries(remembered('overview') ?? {}).filter(([, one]) => !one || isEnough(one)));

const TODAY_LATER = 'Dnešek se počítá, až skončí.';

/** `part` is "vaha" when the weight is what to show at once. */
export async function overview({ session, signal, part }) {
  const { today } = session();
  let length = 7;
  let to = today;
  let offline = false;
  const told = standing();
  let missing = false;
  /** Index of the chosen day of each chart, or of the week in a quarter; null for none. */
  let day = null;
  let point = null;
  /** Of which period the chosen weight is. */
  let pointOf = null;
  /** Are all meals with the most fat shown? */
  let isWhole = false;
  let isNourishmentOpen = false;
  let isVarietyOpen = false;
  /** Are all values of the averages shown? */
  let isAll = false;
  /** Are the days, or the weeks, listed in words? */
  let isInWords = false;
  const wordsToggled = ({ target }) => { isInWords = target.open; };
  /** Which value the chart shows; null until the person chooses one. */
  let chosenMeasure = null;
  const measurePick = measurePicker((name) => {
    chosenMeasure = name;
    drawChart(known[nameOf()]);
  });
  /** The chart of the chosen value. The heading stays in the page when the value changes, and with it the focus. */
  const courseTitle = h('h2', {});
  const courseBody = h('div', { class: 'course-body' });
  const chartCard = h('section', { class: 'course' }, h('div', { class: 'heading' }, courseTitle, measurePick.element), courseBody);

  /** What the server said about each shown period, the latest ones also without a signal. */
  const known = rememberedPeriods();
  const nameOf = () => (to === today ? `last-${length}` : `${to}-${length}`);
  /** The weight stands for the present, only next to an earlier quarter it is of the same days. */
  const isWeightPast = () => length === QUARTER && to !== today;

  const switcher = h('div', { class: 'choices periods', role: 'group', 'aria-label': 'Období' });
  const body = h('div', { class: 'plain-page-part' });
  /** What is less important than the weight. */
  const lower = h('div', { class: 'plain-page-part' });
  /** Weights that wait for a word of the person come before all else. */
  const doubts = h('div', { class: 'plain-page-part' });
  const top = h('div', { class: 'plain-page-part' });
  /** What the last finished week was like: another question than the chosen days, so it is apart from them. */
  const lookBack = h('div', { class: 'plain-page-part' });
  /** Under the weight when something stands out, else at the end. */
  const repeats = h('div', { class: 'plain-page-part' });
  const weightBox = h('section', {});
  const waist = waistPart({ today, reload: () => load() });
  const end = h('div', { class: 'plain-page-part' });

  const move = async (by) => {
    to = addDays(to, by * length);
    if (to > today) to = today;
    day = null;
    draw();
    await load();
  };
  const choose = async (next) => {
    length = next;
    day = null;
    draw();
    await load();
  };
  /** One week of a quarter by its days. */
  const openWeek = (week) => {
    to = week.to;
    choose(7);
    switcher.querySelector('[data-focus="period-7"]').focus({ preventScroll: true });
    switcher.scrollIntoView({ block: 'start' });
  };

  const drawSwitcher = () => {
    const from = addDays(to, 1 - length);
    fill(switcher,
      PERIODS.map(([days, label]) => h('button', { type: 'button', 'aria-pressed': String(days === length), 'data-focus': `period-${days}`, onclick: () => choose(days) }, label)),
      h('div', { class: 'period' },
        h('button', { type: 'button', class: 'icon-only', 'aria-label': 'Dřívější období', 'data-focus': 'earlier', onclick: () => move(-1) }, icon('back')),
        h('p', { role: 'status' }, period(from, to)),
        h('button', { type: 'button', class: 'icon-only later', 'aria-label': 'Pozdější období', 'data-focus': 'later', disabled: to === today, onclick: () => move(1) }, icon('back'))));
  };

  /** One value by days, and the line that says what the chosen day was like. */
  const byDays = ({ statistics, nourishment }, name) => {
    const { days, missing: unknown } = statistics;
    const measure = measureOf(name, statistics);
    const values = dayWords(measure, statistics);
    const over = name === 'fat' ? periodWords(statistics).over : '';
    const byDate = new Map(days.map((one) => [one.date, one]));
    const dates = daysFrom(addDays(to, 1 - length), length);
    if (day === null) {
      day = dates.findLastIndex((date) => isKnown(byDate.get(date)));
      if (day < 0) day = null;
    }
    const chosen = h('p', { class: 'chosen', role: 'status' });
    const drawChosen = () => {
      if (day === null) return;
      const date = dates[day];
      const one = byDate.get(date);
      fill(chosen,
        h('span', {}, h('strong', {}, `${dayName(date, today)} `),
          isKnown(one) ? values(one) : one ? 'bez hodnot' : 'nic zapsaného'),
        h('a', { class: 'button link', href: dayAddress(date) }, 'Otevřít'));
    };
    const shown = dates.map((date) => {
      const one = byDate.get(date);
      const value = isKnown(one) ? measure.of(one) : null;
      return {
        value, over: value !== null && measure.isOver(one), isLeast: value !== null && measure.isAtLeast(one), isUntold: isKnown(one) && value === null,
        unsure: one?.missing > 0 || (value !== null && measure.isAtLeast(one)), name: length === 7 ? shortWeekday(date) : `${dayOfMonth(date)}.`,
      };
    });
    const chart = columns({
      label: `${[`${measure.title} po dnech`, measure.aim?.text].filter(Boolean).join(', ')}. ${over}`.trim(),
      days: shown, limit: measure.aim, picked: () => day, pick: (index) => {
        if (day === index) return;
        day = index;
        drawChosen();
      },
    });
    drawChosen();
    const hints = [
      shown.some(({ isLeast }) => isLeast) ? 'Otazník znamená, že je to aspoň tolik: některé jídlo hodnotu neuvádí.'
        : unknown > 0 && `Otazník znamená, že u toho dne ${unknown === 1 ? 'chybí hodnoty jednoho jídla' : 'něčemu chybí hodnoty'}.`,
      shown.some(({ isUntold }) => isUntold) && 'Kde sloupec chybí, tam hodnotu u\u00a0velké části jídla neznáme, nebo není nic zapsané.',
      fiberNote(name, nourishment),
      days.some((one) => !one.finished) && TODAY_LATER,
    ].filter(Boolean).join(' ');
    return [
      over && h('p', {}, over),
      chart.element, chosen, hints && h('p', { class: 'hint' }, hints),
      h('details', { open: isInWords, ontoggle: wordsToggled }, h('summary', {}, 'Po dnech slovy'),
        h('ul', { class: 'again-list' }, dates.filter((date) => byDate.has(date)).reverse().map((date) => {
          const one = byDate.get(date);
          return h('li', {}, h('a', { class: 'again', href: dayAddress(date) }, h('strong', {}, dayName(date, today)),
            h('small', {}, isKnown(one) ? values(one) : 'bez hodnot')));
        }))),
    ];
  };
  const fiberNote = (name, nourishment) => (name === 'fiber' && nourishment ? silentWords(nourishment.fiber).trim() : '');

  const byWeeks = ({ quarter, nourishment }, name) => valueByWeeks(quarter, {
    name, picked: () => day, pick: (index) => { day = index; }, open: openWeek, note: fiberNote(name, nourishment), isInWords, wordsToggled,
  });

  const drawChart = (shown) => {
    const period = shown.quarter ?? shown.statistics;
    const name = chosenMeasure && isTold(chosenMeasure, period) ? chosenMeasure : firstMeasure(period);
    measurePick.show(name, period);
    courseTitle.textContent = shown.quarter ? 'Po týdnech' : 'Po dnech';
    fill(courseBody, (shown.quarter ? byWeeks : byDays)(shown, name));
  };

  /** What a usual day had; `all` are the days it is of. */
  const averagesOf = (all, eaten, isOfWeek, nourishment) => all.enough && [averagesTable(all, eaten, {
    name: isOfWeek ? 'Průměr na den' : 'Průměr',
    // Refused with too many foods: then nobody knows.
    isFiberSure: nourishment?.fiber.maybe_missing === 0, isWhole: isAll,
    toggled: (isWhole) => { isAll = isWhole; drawBody(); },
  }), energyFrom(all, eaten.fat_limit !== null)];

  /** The order is the server's. A fat that is only possible is there too, so the bars are the upper estimate. */
  const sources = (list) => {
    const most = Math.max(...list.map((one) => one.fat_high));
    const shownOnes = isWhole ? list : list.slice(0, FIRST_SOURCES);
    return h('section', {}, h('h2', {}, 'Odkud byl tuk'),
      h('ul', { class: 'sources' }, shownOnes.map((one) => {
        const { title, count, entry } = one;
        const part = h('i', { 'aria-hidden': 'true' });
        part.style.width = `${most > 0 ? (one.fat_high / most) * 100 : 0}%`;
        const inside = [h('strong', {}, title), h('span', {}, `${eatenFat(one, one.incomplete)} tuku${count > 1 ? `, ${count}krát` : ''}`), part];
        return h('li', {}, entry ? h('a', { href: `#/entries/${entry.date}/${entry.id}` }, inside) : h('div', {}, inside));
      })),
      shownOnes.length < list.length && h('button', { type: 'button', class: 'link', 'data-focus': 'all-sources', 'aria-label': 'Víc jídel s\u00a0tukem', onclick: () => {
        isWhole = true;
        drawBody();
        lower.querySelector(`.sources > li:nth-child(${FIRST_SOURCES + 1}) > a`)?.focus({ preventScroll: true });
      } }, 'Víc'));
  };

  const drawBody = () => {
    const shown = known[nameOf()];
    const { statistics, quarter } = shown ?? {};
    const isWritten = quarter ? quarter.all.written > 0 : statistics?.days.length > 0;
    const eaten = quarter ?? statistics;
    // The balance is of days up to yesterday, one more than the others. One kept
    // by an older version has no averages: then those of the others stand apart.
    const week = shown?.week;
    const isOfWeek = Boolean(week?.all);
    const all = isOfWeek ? week.all : eaten?.all;
    const averages = shown && averagesOf(all, eaten, isOfWeek, shown.nourishment);
    if (shown && isWritten) drawChart(shown);
    told.say(offline && (shown ? 'Bez signálu. Tohle je poslední známý stav.' : 'Bez signálu. Tohle období telefon nezná, zkus to později.'));
    fill(body,
      !shown && !offline && h('p', { class: `hint ${missing ? '' : 'loading'}` }, missing ? 'Tohle období se nepovedlo načíst.' : 'Načítá se…'),
      week && (isOfWeek || week.low_days > 0) && h('section', { class: 'balance averages' },
        h('div', { class: 'heading' }, h('h2', {}, 'Posledních 7 dní'), h('span', { class: 'hint' }, periodOfWeek(week.from, week.to))),
        weekWords(week, strongerAdvice(week, known.summary), known.weight?.now, isOfWeek ? averages : null)),
      shown && !isOfWeek && all.written > 0 && h('section', { class: 'averages' }, h('h2', {}, 'Průměr na den'), averages, h('p', { class: 'hint' }, periodWords(eaten).stands)),
      shown && (isWritten ? chartCard : h('p', { class: 'empty' }, quarter && to === today ? NOTHING_FINISHED : 'V tomhle období není nic zapsané.')));
    fill(lower, eaten?.fat_sources.length > 0 && sources(eaten.fat_sources),
      shown?.nourishment && nourishmentCard(shown.nourishment, isNourishmentOpen, (isOpen) => { isNourishmentOpen = isOpen; }),
      varietyCard(shown?.nourishment?.variety, isVarietyOpen, (isOpen) => { isVarietyOpen = isOpen; }));
  };

  const write = async (stored, isRefused) => {
    if (!await askWeight(stored, isRefused)) return;
    point = null;
    await load();
  };
  const shownWeight = () => (isWeightPast() ? known[nameOf()]?.weight : known.weight);
  /** One that the server does not have yet. An unusual one waits for a word of the person. */
  const unsentWeight = (job) => {
    const { key, date, kg, state, problem } = job;
    return h('div', { class: 'unsent-weight' },
      h('p', {}, h('strong', {}, kg === null ? `Smazat váhu, ${dayName(date, today).toLocaleLowerCase('cs')}` : `${dayName(date, today)} ${kilograms(kg)}`)),
      state === 'refused' ? status('missing', problem) : status('sending', problem ?? 'Odesílá se'),
      h('div', { class: 'actions' },
        state === 'refused' && (againWords(job) ? h('button', { type: 'button', onclick: () => resendWeight(job) }, againWords(job))
          : kg !== null && h('button', { type: 'button', onclick: () => write({ date, kg }, true) }, 'Upravit')),
        h('button', { type: 'button', class: 'link', onclick: () => dropWeight(key) }, 'Zahodit')));
  };
  const drawWeight = () => {
    const isPast = isWeightPast();
    const trend = shownWeight();
    const kept = known.keeping?.kept;
    // The trend stays around a weight that is kept and would run through a word
    // at its line; the sentence over the chart says which one it is.
    const goal = trend?.goal ? { value: trend.goal.kg, text: `cíl ${kilograms(trend.goal.kg)}` } : kept && { value: kept.kg, text: null };
    const points = trend?.points ?? [];
    const chosen = h('p', { class: 'chosen', role: 'status' });
    const first = points[0]?.date;
    const span = points.length > 1 ? (Date.parse(points.at(-1).date) - Date.parse(first)) : 1;
    const of = isPast ? nameOf() : null;
    if (of !== pointOf || point >= points.length) point = null;
    pointOf = of;
    /** The last one until somebody picks another, also when a newer one comes. */
    const picked = () => point ?? points.length - 1;
    const drawChosen = () => {
      if (points.length === 0) return;
      const { date, kg, trend: smooth } = points[picked()];
      fill(chosen, h('span', {}, h('strong', {}, `${dayName(date, today)} `), `${kilograms(kg)}, vyhlazeně ${kilograms(smooth)}`),
        h('button', { type: 'button', class: 'link', onclick: () => write({ date, kg }) }, 'Opravit'));
    };
    drawChosen();
    fill(weightBox,
      h('div', { class: 'heading' }, h('h2', {}, 'Váha'), h('button', { type: 'button', 'data-focus': 'weigh', onclick: () => write(null) }, 'Zapsat váhu')),
      unsentWeights().filter(({ state }) => state !== 'refused').map(unsentWeight),
      trend && (isPast ? pastWeightWords(trend) : weightWords(trend, kept)),
      points.length > 1 && [
        course({
          label: `Váha od ${longDay(first)} do ${longDay(points.at(-1).date)}`,
          points: points.map(({ date, kg, trend: smooth }) => ({ at: (Date.parse(date) - Date.parse(first)) / span, value: kg, trend: smooth })),
          goal,
          write: (value) => number(value), ends: [shortDay(first), shortDay(points.at(-1).date)],
          picked, pick: (index) => { if (index !== picked()) { point = index; drawChosen(); } },
        }).element,
        chosen,
        h('p', { class: 'hint' }, 'Tečky jsou jednotlivá vážení, čára je vyhlazená. Den ode dne váha skáče hlavně kvůli vodě.'),
      ],
      !isPast && needWords(known.energy),
      points.length > 0 && h('details', {}, h('summary', {}, 'Všechna vážení'),
        h('ul', { class: 'again-list' }, [...points].reverse().map(({ date, kg }) => h('li', {},
          h('button', { type: 'button', class: 'again', onclick: () => write({ date, kg }) }, h('strong', {}, kilograms(kg)), h('small', {}, dayName(date, today))))))));
  };

  /** Does the notice about too little food in the last days hold? */
  const isLittle = () => known['last-7']?.week?.low_days > 0;
  /** And is it on the screen over the look back? Then it has the advice for both. */
  const isSaid = () => isLittle() && nameOf() === 'last-7';
  /** What does not depend on the chosen days: over them and under them. */
  const drawRest = () => {
    const { summary, energy, patterns } = known;
    const repeated = h('section', {}, h('h2', { tabindex: -1 }, 'Co se opakuje před potížemi'), patterns && patternWords(patterns));
    const show = () => {
      repeated.scrollIntoView({ block: 'start' });
      repeated.firstElementChild.focus({ preventScroll: true });
    };
    fill(top, keepingWords(known.keeping, load) ?? needProposal(energy, load),
      patterns && strongest(patterns) && h('p', { class: 'quiet-link' }, h('button', { type: 'button', class: 'link', 'data-focus': 'patterns', onclick: show }, strongest(patterns))));
    fill(lookBack, weekSummary(summary, { onDiet: onDiet(), isLittle: isLittle(), isSaid: isSaid(), isLowest: cannotGoLower(energy) }));
    const isFound = patterns && strongest(patterns) !== null;
    fill(repeats, isFound && repeated);
    fill(end,
      patterns && !isFound && repeated,
      h('a', { class: 'button', href: '#/report' }, 'Zpráva pro lékaře'));
  };

  let drawn = '';
  let drawnRest = '';
  let drawnDoubts = '[]';
  /** Leaves the screen alone when nothing changed: an open list stays open. */
  const draw = steady(() => {
    const shape = JSON.stringify([length, to, offline, missing, known[nameOf()], known.weight?.now ?? null, isLosing(), known.summary?.enough && known.summary.eat_more]);
    if (shape !== drawn) {
      drawn = shape;
      drawSwitcher();
      drawBody();
    }
    const rest = JSON.stringify([known.summary, known.energy, known.keeping, known.patterns, isLosing(), onDiet(), isLittle(), isSaid()]);
    if (rest !== drawnRest) {
      drawnRest = rest;
      drawRest();
    }
    const asked = JSON.stringify(doubtfulWeights());
    if (asked !== drawnDoubts) {
      drawnDoubts = asked;
      fill(doubts, doubtfulWeights().length > 0 && h('section', {}, h('h2', {}, 'Váha čeká na tvoje rozhodnutí'), doubtfulWeights().map(unsentWeight)));
    }
    const weight = JSON.stringify([isWeightPast() && nameOf(), shownWeight() ?? null, known.keeping?.kept, known.energy ?? null, unsentWeights().map(({ key, kg, state, problem }) => [key, kg, state, problem])]);
    if (weight !== weightBox.dataset.shape) {
      weightBox.dataset.shape = weight;
      drawWeight();
    }
    waist.draw(known.waist);
  }, signal);

  const load = refreshing(async () => {
    const [name, last, days] = [nameOf(), to, length];
    try {
      const isQuarter = days === QUARTER;
      const [numbers, week, nourishment, pastWeight, weight, summary, energy, patterns, keeping, waists] = await Promise.all([
        isQuarter ? api.quarter(last) : api.statistics(addDays(last, 1 - days), last),
        // The balance is about the last seven days, so it stands with them only.
        days === 7 && last === today ? api.week(today) : null,
        // With the balance it is about the same finished days: today is in neither of them.
        api.nourishment(addDays(last, days === 7 && last === today ? -days : 1 - days), last).catch(nothingWhenRefused),
        isQuarter && last !== today ? api.weights(addDays(last, 1 - days), last) : null,
        api.weights(addDays(today, 1 - WEIGHT_DAYS), today),
        api.summary(),
        api.energy(),
        api.patterns(addDays(today, 1 - PATTERN_DAYS), today).catch(nothingWhenRefused),
        api.keeping(),
        api.waists(addDays(today, 1 - WAIST_DAYS), today),
        // The words follow the diet and the goal, which may have changed in another phone.
        loadPerson(),
      ]);
      Object.assign(known, { [name]: { [isQuarter ? 'quarter' : 'statistics']: numbers, week, nourishment, weight: pastWeight }, weight, summary, energy, patterns, keeping, waist: waists });
      offline = false;
      missing = false;
      const kept = Object.fromEntries(['weight', 'summary', 'energy', 'patterns', 'keeping', 'waist', ...PERIODS.map(([count]) => `last-${count}`)].filter((one) => known[one]).map((one) => [one, known[one]]));
      remember('overview', kept);
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      offline = problem.unreachable;
      missing = !offline;
    }
    await untouched();
    if (!signal.aborted) draw();
    return offline || missing ? 'offline' : 'settled';
  }, signal);
  queue.addEventListener('change', draw, { signal });
  queue.addEventListener('sent', ({ detail: { job } }) => { if (['weight', 'waist'].includes(job.kind)) load(); }, { signal });
  draw();
  load();
  // What has to be decided about a weight stands at the top already.
  if (part === 'weight' && doubtfulWeights().length === 0) {
    let shown = null;
    const showWeight = () => {
      if (signal.aborted || (shown !== null && Math.abs(scrollY - shown) > 1)) return;
      weightBox.scrollIntoView({ block: 'start' });
      shown = scrollY;
    };
    requestAnimationFrame(showWeight);
    // What comes from the server moves it; who has scrolled meanwhile is left alone.
    document.addEventListener('loaded', () => requestAnimationFrame(showWeight), { once: true, signal });
  }

  return h('section', { class: 'plain-page overview' },
    h('h1', {}, 'Přehled'),
    doubts, top, switcher, body, weightBox, waist.element, repeats, lower, lookBack, end,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, told.element, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}
