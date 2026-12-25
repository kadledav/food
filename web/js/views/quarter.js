// A quarter of a year in "Přehled", by weeks. The numbers are the server's.

import { columns } from '../chart.js';
import { fill, h } from '../dom.js';
import { dayMonth, grams, kcal, outOf, period, plural } from '../format.js';
import { fatAim, fatOf, overDays, periodWords } from './period-words.js';

export const QUARTER = 91;
/** Instead of the cards: a quarter does not say whether there is something today. */
export const NOTHING_FINISHED = 'Zatím tu není žádný zapsaný den, který už skončil. Dnešek se počítá, až skončí.';

const wholeDays = (count) => plural(count, 'celý den', 'celé dny', 'celých dní');

/**
 * The cards of the fat and of the energy, when some day that is over is
 * written. `picked()` returns the index of the chosen week, null for none yet,
 * `pick` gets a new one; `open` gets a week that the person wants to see by days.
 */
export function quarterCards(quarter, { picked, pick, open }) {
  const { weeks, fat_limit: limit, target } = quarter;
  const aim = fatAim(quarter);
  const fat = (average) => fatOf(average, limit);
  const words = periodWords(quarter);
  const said = [words.average, words.over].filter(Boolean).join(' ');
  const isOver = ({ average }) => limit !== null && average !== null && average.fat_high > limit;
  /** One week in a line. */
  const values = (week) => {
    const { days: count, written, complete, enough, over, average } = week;
    if (written === 0) return 'nic zapsaného';
    const eaten = (days) => `${grams(fat(average) * days, aim ? aim.value * days : undefined)} tuku`;
    const energy = (days) => kcal(average.kcal * days);
    const told = !average ? [`žádný celý den, zapsané ${written} ${outOf(count)}`]
      : enough ? [`průměr ${eaten(1)} na den${isOver(week) ? ' (přes limit)' : ''} a\u00a0${energy(1)}`, `${wholeDays(complete)} ${outOf(count)}`]
        // One or two days are no average: what they had, and nothing about the others.
        : [`jen ${wholeDays(complete)} ${outOf(count)}`, `${complete === 1 ? 'měl' : 'dohromady měly'} ${eaten(complete)} a\u00a0${energy(complete)}`];
    return [...told, over > 0 && overDays(week)].filter(Boolean).join(', ');
  };
  const nameOf = ({ from, to }) => period(from, to);
  const openButton = (week, what) => h('button', { type: 'button', class: 'link', 'aria-label': `Otevřít týden ${nameOf(week)}`, onclick: () => open(week) }, what);

  const last = weeks.findLastIndex(({ average }) => average !== null);
  const chosenIndex = () => picked() ?? (last < 0 ? null : last);
  const chosen = h('p', { class: 'chosen', role: 'status' });
  const charts = [];
  const drawChosen = () => {
    if (chosenIndex() === null) return;
    const week = weeks[chosenIndex()];
    fill(chosen, h('span', {}, h('strong', {}, `${nameOf(week)} `), values(week)), openButton(week, 'Otevřít'));
  };
  const choose = (index) => {
    if (chosenIndex() === index) return;
    pick(index);
    drawChosen();
    // Both charts show the same week.
    for (const chart of charts) chart.redraw();
  };
  const chart = (name, value, over, to, about) => columns({
    label: `${[`${name} po týdnech`, to?.text].filter(Boolean).join(', ')}. ${about}`,
    days: weeks.map((week) => ({
      value: week.average && value(week.average), over: over(week), unsure: week.average !== null && !week.enough, name: dayMonth(week.from),
    })),
    limit: to, picked: chosenIndex, pick: choose,
  });
  charts.push(
    chart('Tuk', fat, isOver, aim, `${said} ${words.stands}`.trim()),
    chart('Energie', (average) => average.kcal, () => false, target && { value: target.kcal, text: `cíl ${kcal(target.kcal)}` }, words.energy));
  drawChosen();

  const isUnsure = weeks.some(({ average, enough }) => average && !enough);
  const isEmpty = weeks.some(({ average }) => average === null);
  return {
    fat: h('section', {}, h('h2', {}, 'Tuk'),
      said && h('p', {}, said),
      h('p', { class: 'hint' }, words.stands),
      charts[0].element, chosen,
      (isUnsure || isEmpty) && h('p', { class: 'hint' }, [
        'Sloupec je průměr na den za jeden týden.',
        isUnsure && 'Otazník znamená, že má jen jeden nebo dva celé dny.',
        isEmpty && 'Kde sloupec chybí, tam není žádný celý den.',
      ].filter(Boolean).join(' '))),
    energy: h('section', {}, h('h2', {}, 'Energie'),
      words.energy && h('p', {}, words.energy),
      charts[1].element,
      h('details', {}, h('summary', {}, 'Po týdnech slovy'),
        h('ul', { class: 'again-list' }, [...weeks].reverse().map((week) => h('li', {},
          h('button', { type: 'button', class: 'again', onclick: () => open(week) }, h('strong', {}, nameOf(week)), h('small', {}, values(week)))))))),
  };
}
