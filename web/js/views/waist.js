// The waist in "Přehled", under the weight. Until there is one it is only a
// quiet way to write it down.

import { course } from '../chart.js';
import { fill, h } from '../dom.js';
import { centimetres, dayName, longDay, number, shortDay } from '../format.js';
import { status } from '../parts.js';
import { againWords, askWaist, dropWaist, resendWaist, unsentWaists } from '../waist.js';

const hundredths = new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: 2 });

/** The same sentence whatever the number is: it is no judgement. */
const ratioWords = ({ share, half }) => `To je ${hundredths.format(share)} výšky. Britské zdravotnické doporučení (NICE) je držet pas pod polovinou výšky, u\u00a0tebe tedy pod ${centimetres(half)}.`;

/** Returns {element, draw}; `draw` gets what the server said, `reload` is called after a change. */
export function waistPart({ today, reload }) {
  const element = h('div', { class: 'plain-page-part' });
  /** Index of the chosen measurement, null for the last one. */
  let point = null;
  let drawn = '';

  const write = async (stored, isRefused) => {
    if (!await askWaist(stored, isRefused)) return;
    point = null;
    await reload();
  };
  /** One that the server does not have yet, or did not take. */
  const unsentWaist = (job) => {
    const { key, date, cm, state, problem } = job;
    const day = dayName(date, today);
    return h('div', { class: 'unsent-weight' },
      h('p', {}, h('strong', {}, cm === null ? `Smazat pas, ${day.toLocaleLowerCase('cs')}` : `${day} ${centimetres(cm)}`)),
      state === 'refused' ? status('missing', problem) : status('sending', problem ?? 'Odesílá se'),
      h('div', { class: 'actions' },
        state === 'refused' && (againWords(job) ? h('button', { type: 'button', onclick: () => resendWaist(job) }, againWords(job))
          : cm !== null && h('button', { type: 'button', onclick: () => write({ date, cm }, true) }, 'Upravit')),
        h('button', { type: 'button', class: 'link', onclick: () => dropWaist(key) }, 'Zahodit')));
  };

  const chart = (points) => {
    const first = Date.parse(points[0].date);
    const span = Date.parse(points.at(-1).date) - first;
    if (point >= points.length) point = null;
    /** The last one until somebody picks another, also when a newer one comes. */
    const picked = () => point ?? points.length - 1;
    const chosen = h('p', { class: 'chosen', role: 'status' });
    const drawChosen = () => {
      const { date, cm } = points[picked()];
      fill(chosen, h('span', {}, h('strong', {}, `${dayName(date, today)} `), centimetres(cm)),
        h('button', { type: 'button', class: 'link', 'aria-label': 'Opravit pas', onclick: () => write({ date, cm }) }, 'Opravit'));
    };
    drawChosen();
    return [
      course({
        label: `Pas od ${longDay(points[0].date)} do ${longDay(points.at(-1).date)}`,
        // There are too few of them to be smoothed.
        points: points.map(({ date, cm }) => ({ at: (Date.parse(date) - first) / span, value: cm, trend: cm })),
        write: number, ends: [shortDay(points[0].date), shortDay(points.at(-1).date)],
        picked, pick: (index) => { if (index !== picked()) { point = index; drawChosen(); } },
      }).element,
      chosen,
    ];
  };

  /** Leaves it alone when nothing changed: an open list stays open. */
  const draw = (waists) => {
    const points = waists?.points ?? [];
    const jobs = unsentWaists();
    const shape = JSON.stringify([points, waists?.ratio, jobs.map(({ key, cm, state, problem }) => [key, cm, state, problem])]);
    if (shape === drawn) return;
    drawn = shape;
    const add = (quiet) => h('button', { type: 'button', class: quiet && 'link', 'data-focus': 'measure', onclick: () => write(null) }, 'Zapsat pas');
    if (points.length + jobs.length === 0) return void fill(element, h('p', { class: 'quiet-link' }, add(true)));
    const last = points.at(-1);
    fill(element, h('section', { class: 'waist' },
      h('div', { class: 'heading' }, h('h2', {}, 'Pas'), add(false)),
      jobs.map(unsentWaist),
      last && h('p', { class: 'weight-now' }, h('strong', {}, centimetres(last.cm)), h('span', {}, ` ${dayName(last.date, today).toLocaleLowerCase('cs')}`)),
      waists?.ratio && h('p', {}, ratioWords(waists.ratio)),
      points.length > 1 && chart(points),
      last && h('details', {}, h('summary', {}, 'Všechna měření pasu'),
        h('ul', { class: 'again-list' }, [...points].reverse().map(({ date, cm }) => h('li', {},
          h('button', { type: 'button', class: 'again', onclick: () => write({ date, cm }) }, h('strong', {}, centimetres(cm)), h('small', {}, dayName(date, today)))))))));
  };
  return { element, draw };
}
