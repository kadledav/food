// A quarter of a year in "Přehled", by weeks. An average is only of whole
// days, and next to it is always on how many of them it stands: a hole in the
// diary must not look like less fat. The numbers are the server's.

import { columns } from '../chart.js';
import { fill, h } from '../dom.js';
import { dayMonth, grams, kcal, outOf, period, plural } from '../format.js';

export const QUARTER = 91;
/** Instead of the cards: a quarter does not say whether there is something today. */
export const NOTHING_FINISHED = 'Zatím tu není žádný zapsaný den, který už skončil. Dnešek se počítá, až skončí.';
/** So many whole days are not `enough` for the server. */
const FEW = ['Zapsaný celý není žádný den', 'Zapsaný celý je jen 1\u00a0den', 'Zapsané celé jsou jen 2\u00a0dny'];

const days = (count) => plural(count, 'den', 'dny', 'dní');
const wholeDays = (count) => plural(count, 'celý den', 'celé dny', 'celých dní');

/**
 * What the diary says about the fat and the energy of the days that are over;
 * `aim` is the limit of the diet, or else the target.
 */
function sentences({ all, fat_limit: limit, target }, fatOf, aim) {
  const { days: count, written, complete, enough, over, average } = all;
  // Of a day with something missing nobody knows whether it was within the limit.
  const unsure = written > complete;
  const overWords = over > 0 ? `Přes limit ${over === 1 ? 'byl' : over < 5 ? 'byly' : 'bylo'} ${unsure ? 'nejméně ' : ''}${days(over)} ${outOf(written)} zapsaných.`
    : unsure ? 'Do limitu se vešel každý celý den, u\u00a0neúplných se to neví.' : 'Do limitu se vešel každý zapsaný den.';
  const said = [
    enough && `Průměr celých dní je ${grams(fatOf(average), aim?.value)} na den${aim ? `, ${aim.text}` : ''}.`,
    limit !== null && (over > 0 || complete > 0) && overWords,
  ].filter(Boolean).join(' ');
  return {
    fat: said,
    stands: enough ? `Průměr stojí na ${complete} celých dnech ${outOf(count)}. Dny bez zápisu a\u00a0neúplné v\u00a0něm nejsou.`
      : `${FEW[complete]} ${outOf(count)}, průměr by nic neřekl.`,
    energy: enough ? `Průměr ze stejných ${complete} dní je ${kcal(average.kcal)} na den${target ? `, cíl ${kcal(target.kcal)}` : ''}.` : '',
  };
}

/**
 * The cards of the fat and of the energy, when some day that is over is
 * written. `aim` {value, text} is what the fat is compared with, null for
 * nothing, `fatOf` picks the fat that belongs to it.
 * `picked()` returns the index of the chosen week, null for none yet, `pick`
 * gets a new one; `open` gets a week that the person wants to see by days.
 */
export function quarterCards(quarter, { aim, fatOf, picked, pick, open }) {
  const { weeks, fat_limit: limit, target } = quarter;
  const words = sentences(quarter, fatOf, aim);
  const isOver = ({ average }) => limit !== null && average !== null && average.fat_high > limit;
  /** One week in a line. */
  const values = (week) => {
    const { days: count, written, complete, over, average } = week;
    if (written === 0) return 'nic zapsaného';
    return [
      average && `průměr ${grams(fatOf(average), aim?.value)} tuku na den${isOver(week) ? ' (přes limit)' : ''} a\u00a0${kcal(average.kcal)}`,
      average ? `${wholeDays(complete)} ${outOf(count)}` : `žádný celý den, zapsané ${written} ${outOf(count)}`,
      over > 0 && `přes limit ${days(over)}`,
    ].filter(Boolean).join(', ');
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
  const chart = (name, value, over, to, said) => columns({
    label: `${[`${name} po týdnech`, to?.text].filter(Boolean).join(', ')}. ${said}`,
    days: weeks.map((week) => ({
      value: week.average && value(week.average), over: over(week), unsure: week.average !== null && !week.enough, name: dayMonth(week.from),
    })),
    limit: to, picked: chosenIndex, pick: choose,
  });
  charts.push(
    chart('Tuk', fatOf, isOver, aim, `${words.fat} ${words.stands}`.trim()),
    chart('Energie', (average) => average.kcal, () => false, target && { value: target.kcal, text: `cíl ${kcal(target.kcal)}` }, words.energy));
  drawChosen();

  const isUnsure = weeks.some(({ average, enough }) => average && !enough);
  const isEmpty = weeks.some(({ average }) => average === null);
  return {
    fat: h('section', {}, h('h2', {}, 'Tuk'),
      words.fat && h('p', {}, words.fat),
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
