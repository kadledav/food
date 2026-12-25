// How somebody uses the app and what the model costs because of them, in words
// and by weeks and months. The same for the own numbers and for those that an
// administrator sees of others.

import { fill, h } from './dom.js';
import { choice } from './form.js';
import { addDays, dollars, longMonth, plural, shortDay } from './format.js';

/** How many weeks or months are shown before somebody asks for older ones. */
const SHOWN = 6;

const requestsOf = (count) => plural(count, 'rozbor', 'rozbory', 'rozborů');

/** "21 rozborů (2 se nepovedly)" */
export function requestWords({ requests, unusable, failed }) {
  const lost = unusable + failed;
  return `${requestsOf(requests)}${lost > 0 ? ` (${lost}\u00a0se\u00a0${lost === 1 ? 'nepovedl' : lost < 5 ? 'nepovedly' : 'nepovedlo'})` : ''}`;
}

/** What `dollars` can say exactly. */
const CENT = 10_000;
/** "0,02 $", "aspoň 0,02 $" when the price of some model is not known; less than a cent of it says nothing about all. */
export function costWords({ cost, unpriced }) {
  if (unpriced > 0) return cost >= CENT ? `aspoň ${dollars(cost)}` : 'cena neznámá';
  return dollars(cost);
}

/** "5 dní, 17 jídel" */
const writtenWords = ({ days, meals }) => (meals > 0 ? `${plural(days, 'den', 'dny', 'dní')}, ${plural(meals, 'jídlo', 'jídla', 'jídel')}` : 'nic zapsaného');

/** All about a week or a month in one line; the calls of the model are not known from before `since`. */
export const useWords = (one, since) => [writtenWords(one), one.to >= since && requestWords(one)].filter(Boolean).join(', ');

/** "21. až 27. 12." */
function weekName({ from, to }, index) {
  if (index === 0) return 'Tento týden';
  if (index === 1) return 'Minulý týden';
  const [first, last] = [from, to].map((day) => shortDay(day).replaceAll(' ', '\u00a0'));
  return `${from.slice(0, 7) === to.slice(0, 7) ? `${Number(from.slice(8))}.` : first} až ${last}`;
}
const monthNameOf = ({ from }, index) => (index === 0 ? 'Tento měsíc' : longMonth(from));

const row = (name, words, cost) => h('li', {}, h('strong', {}, name), h('span', { class: 'cost' }, cost), h('small', {}, words));

/** Weeks and months back, one or the other. */
export function pastPart({ weeks, months, since }) {
  const list = h('ul', { class: 'spending' });
  const more = h('div', {});
  const kinds = { weeks: [weeks, weekName], months: [months, monthNameOf] };
  const draw = (kind, isWhole = false) => {
    const [all, nameOf] = kinds[kind];
    fill(list, all.slice(0, isWhole ? undefined : SHOWN).map((one, index) => row(nameOf(one, index), useWords(one, since), one.to >= since && costWords(one))));
    fill(more, !isWhole && all.length > SHOWN && h('button', { type: 'button', onclick: () => {
      draw(kind, true);
      // The button is gone, so the keyboard goes on where the new ones begin.
      const next = list.children[SHOWN];
      next.tabIndex = -1;
      next.focus({ preventScroll: true });
    } }, 'Zobrazit starší'));
  };
  const which = choice('spending-by', 'Zpátky', [['weeks', 'Týdny'], ['months', 'Měsíce']], 'weeks', () => draw(which.read()));
  draw('weeks');
  return [which.element, list, more];
}

/** What the prices are, under all of them. */
export const priceHint = (since) => h('p', { class: 'hint' }, `Cena je odhad podle ceníku, přesnou částku zná Claude Console. Rozbory a\u00a0ceny se počítají od ${shortDay(since).replaceAll(' ', '\u00a0')}, jídla i\u00a0dřív.`);

/** "Naposledy včera"; only the day is known. */
export function lastUse(usedOn, since, today) {
  if (usedOn === null) return `Od ${shortDay(since).replaceAll(' ', '\u00a0')} nepoužitý`;
  if (usedOn >= today) return 'Naposledy dnes';
  return `Naposledy ${usedOn === addDays(today, -1) ? 'včera' : shortDay(usedOn).replaceAll(' ', '\u00a0')}`;
}
