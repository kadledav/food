// A quarter of a year in "Přehled", by weeks. The numbers are the server's.

import { columns } from '../chart.js';
import { fill, h } from '../dom.js';
import { dayMonth, kcal, outOf, period, plural } from '../format.js';
import { averageOf, overDays, periodWords } from './period-words.js';
import { measureOf } from './measures.js';

export const QUARTER = 91;
/** Instead of the cards: a quarter does not say whether there is something today. */
export const NOTHING_FINISHED = 'Zatím tu není žádný zapsaný den, který už skončil. Dnešek se počítá, až skončí.';

const wholeDays = (count) => plural(count, 'celý den', 'celé dny', 'celých dní');

/**
 * One value by weeks, the parts of a card, when some day that is over is
 * written. `name` is the value. `picked()` returns the index of the
 * chosen week, null for none yet, `pick` gets a new one; `open` gets a week that
 * the person wants to see by days. `note` is what else is to know of the value.
 * Whether the list of weeks is open (`isInWords`) the screen knows too.
 */
export function valueByWeeks(quarter, { name, picked, pick, open, note, isInWords, wordsToggled }) {
  const { weeks } = quarter;
  const measure = measureOf(name, quarter);
  const fat = measureOf('fat', quarter);
  /** The energy goes with the fat, and next to the others with them. */
  const main = name === 'kcal' ? fat : measure;
  const isOfFat = main === fat || name === 'fat';
  const { over: overWords } = periodWords(quarter);
  const shown = weeks.map(averageOf);
  const isShown = (average) => average !== null && measure.of(average) !== null;
  /** Of fewer days than the others in the line, when some do not say it. */
  const partly = ({ complete, details }) => {
    const count = main.isDetail ? details.days[name] : complete;
    return count < complete ? ` (jen ${outOf(count)}\u00a0celých dnů)` : '';
  };
  /** One week in a line. */
  const values = (week, average) => {
    const { days: count, written, complete, enough, over, total } = week;
    if (written === 0) return 'nic zapsaného';
    const aim = main.aim && { value: main.aim.value };
    const isKnown = average !== null && main.of(average) !== null;
    const told = !average ? [`žádný celý den, zapsané ${written} ${outOf(count)}`]
      : enough ? [isKnown ? `průměr ${main.words(average, aim)} na den${main.isOver(average) ? ' (přes limit)' : ''}${partly(week)} a\u00a0${kcal(average.kcal)}` : `${main.words(average)}, průměr ${kcal(average.kcal)} na den`, `${wholeDays(complete)} ${outOf(count)}`]
        // One or two days are no average: what they had, and nothing about the others.
        : [`jen ${wholeDays(complete)} ${outOf(count)}`, `${complete === 1 ? 'měl' : 'dohromady měly'} ${main.isDetail ? '' : `${main.words(total, aim && { value: aim.value * complete })} a\u00a0`}${kcal(total.kcal)}`];
    return [...told, isOfFat && over > 0 && overDays(week)].filter(Boolean).join(', ');
  };
  const nameOf = ({ from, to }) => period(from, to);
  const openButton = (week, what) => h('button', { type: 'button', class: 'link', 'aria-label': `Otevřít týden ${nameOf(week)}`, onclick: () => open(week) }, what);

  const last = weeks.findLastIndex(({ average }) => average !== null);
  const chosenIndex = () => picked() ?? (last < 0 ? null : last);
  const chosen = h('p', { class: 'chosen', role: 'status' });
  const drawChosen = () => {
    if (chosenIndex() === null) return;
    const week = weeks[chosenIndex()];
    fill(chosen, h('span', {}, h('strong', {}, `${nameOf(week)} `), values(week, shown[chosenIndex()])), openButton(week, 'Otevřít'));
  };
  const said = name === 'fat' ? overWords : '';
  const isFew = (week, index) => isShown(shown[index]) && !week.enough;
  const chart = columns({
    label: `${[`${measure.title} po týdnech`, measure.aim?.text].filter(Boolean).join(', ')}. ${said}`.trim(),
    days: weeks.map((week, index) => {
      const average = shown[index];
      const isThere = isShown(average);
      return { value: isThere ? measure.of(average) : null, over: isThere && measure.isOver(average), unsure: isFew(week, index) || (isThere && measure.isAtLeast(average)), name: dayMonth(week.from) };
    }),
    limit: measure.aim, picked: chosenIndex, pick: (index) => {
      if (chosenIndex() === index) return;
      pick(index);
      drawChosen();
    },
  });
  drawChosen();

  const isLeast = shown.some((average) => isShown(average) && measure.isAtLeast(average));
  const isEmpty = shown.some((average) => !isShown(average));
  const few = weeks.some(isFew) && 'má jen jeden nebo dva celé dny';
  return [
    said && h('p', {}, said),
    chart.element, chosen,
    h('p', { class: 'hint' }, [
      'Sloupec je průměr na den za jeden týden.',
      (few || isLeast) && `Otazník znamená, že ${[few, isLeast && 'je to aspoň tolik'].filter(Boolean).join(' nebo ')}.`,
      isEmpty && (measure.isDetail ? 'Kde sloupec chybí, tam ji známe u\u00a0méně než tří celých dnů.' : 'Kde sloupec chybí, tam není žádný celý den.'),
      note,
    ].filter(Boolean).join(' ')),
    h('details', { open: isInWords, ontoggle: wordsToggled }, h('summary', {}, 'Po týdnech slovy'),
      h('ul', { class: 'again-list' }, weeks.map((week, index) => h('li', {},
        h('button', { type: 'button', class: 'again', onclick: () => open(week) }, h('strong', {}, nameOf(week)), h('small', {}, values(week, shown[index]))))).reverse())),
  ];
}
