// Small charts in SVG, drawn in real pixels, so that their texts keep the size
// chosen in the phone. A finger or the mouse chooses a day; the chart says so
// by `pick` and the screen writes the numbers. What the charts show is always
// written in a list too, so they are only a picture for a screen reader.

import { h, svg } from './dom.js';

/** {element, redraw}: a box that draws `paint(width, height, em)` again whenever its size changes. */
function canvas(kind, label, paint, pick) {
  const box = h('div', { class: `chart ${kind}`, role: 'img', 'aria-label': label });
  let width = 0;
  const redraw = () => {
    if (width === 0) return;
    const { fontSize, height } = getComputedStyle(box);
    box.replaceChildren(paint(width, parseFloat(height), parseFloat(fontSize)));
  };
  new ResizeObserver(([{ contentRect }]) => {
    if (Math.round(contentRect.width) === width) return;
    width = Math.round(contentRect.width);
    redraw();
  }).observe(box);
  const at = (event) => {
    pick(event.clientX - box.getBoundingClientRect().left);
    redraw();
  };
  box.addEventListener('click', at);
  // A mouse needs no click; a finger that moves is scrolling the page.
  box.addEventListener('pointermove', (event) => { if (event.pointerType === 'mouse') at(event); });
  return { element: box, redraw };
}

const text = (x, y, words, anchor, name) => svg('text', { x, y, 'text-anchor': anchor, class: name }, words);
const line = (x1, y1, x2, y2, name) => svg('line', { x1, y1, x2, y2, class: name });

/**
 * One column for each of `days`, {value, over, unsure, name}; `value` null
 * leaves a gap. `limit` {value, text} is a line across. `picked()` returns the
 * index of the chosen day, `pick` gets a new one.
 */
export function columns({ label, days, limit, picked, pick }) {
  let slot = 1;
  const paint = (width, height, em) => {
    const floor = height - em * 1.7;
    // The word for the limit has a line of its own, no column gets in its way,
    // and no question mark over a column.
    const top = em * ((limit ? 2 : 0.8) + (days.some(({ unsure }) => unsure) ? 0.8 : 0));
    slot = width / days.length;
    const most = Math.max(limit?.value ?? 0, ...days.map(({ value }) => value ?? 0), 1);
    const y = (value) => floor - (value / most) * (floor - top);
    const thick = Math.min(slot - 2, em * 1.6);
    // As many names as fit without touching.
    const every = slot >= em * 1.9 ? 1 : Math.ceil((em * 3) / slot);
    const chosen = picked();
    const parts = [chosen !== null && svg('rect', { x: chosen * slot, y: em * 1.4, width: slot, height: floor - em * 1.4, class: 'chart-chosen' })];
    days.forEach(({ value, over: isOver, unsure, name }, index) => {
      const middle = (index + 0.5) * slot;
      if (value !== null) {
        const tall = Math.max(2, floor - y(value));
        parts.push(svg('rect', { x: middle - thick / 2, y: floor - tall, width: thick, height: tall, rx: Math.min(4, thick / 3, tall / 2), class: isOver ? 'chart-over' : 'chart-column' }));
        // Over the column, but where the line of the limit would cross it, inside.
        const above = floor - tall - em * 0.25;
        const crossed = limit && y(limit.value) < above + em * 0.15 && y(limit.value) > above - em * 0.85;
        if (unsure) parts.push(text(middle, crossed ? above + em * 1.2 : above, '?', 'middle', crossed ? 'chart-inside' : 'chart-name'));
      }
      if ((days.length - 1 - index) % every === 0) parts.push(text(middle, height - em * 0.3, name, 'middle', `chart-name ${index === chosen ? 'chart-name-chosen' : ''}`));
    });
    parts.push(line(0, floor, width, floor, 'chart-floor'));
    if (limit) parts.push(line(0, y(limit.value), width, y(limit.value), 'chart-limit'), line(0, em * 0.7, em * 1.4, em * 0.7, 'chart-limit'), text(em * 1.8, em, limit.text, 'start', 'chart-word'));
    return svg('svg', { width, height, viewBox: `0 0 ${width} ${height}` }, parts);
  };
  return canvas('chart-columns', label, paint, (x) => pick(Math.min(days.length - 1, Math.max(0, Math.floor(x / slot)))));
}

const STEPS = [0.2, 0.5, 1, 2, 5, 10, 20, 50];

/**
 * Measured `points` {at, value, trend} as dots with a line through the trend.
 * `at` goes from 0 to 1. `goal` {value, text} is a line when it is near, `text`
 * may be null.
 * `write` words a value of the axis, `ends` are the names of both ends.
 */
export function course({ label, points, goal, write, ends, picked, pick }) {
  let places = [];
  const paint = (width, height, em) => {
    const top = em * 0.8;
    const values = points.flatMap(({ value, trend }) => [value, trend]);
    const near = goal && Math.min(...values.map((value) => Math.abs(value - goal.value))) <= 4 ? goal : null;
    if (near) values.push(near.value);
    const [low, high] = [Math.min(...values), Math.max(...values)];
    const step = STEPS.find((size) => (high - low) / size <= 3.5) ?? 100;
    const from = Math.floor(low / step) * step;
    const to = Math.max(from + step, Math.ceil(high / step) * step);
    const y = (value) => floor - ((value - from) / (to - from)) * (floor - top);
    const marks = Array.from({ length: Math.round((to - from) / step) + 1 }, (_, index) => from + index * step);
    const left = Math.max(...marks.map((mark) => write(mark).length)) * em * 0.5 + em * 0.6;
    const edge = em * 0.5;
    // With a large text both ends do not fit beside each other: the first one goes a line higher.
    const isNarrow = (ends.join('').length + 1) * em * 0.45 > width - left;
    const floor = height - em * (isNarrow ? 2.9 : 1.7);
    const x = (at) => left + edge + at * (width - left - 2 * edge);
    places = points.map(({ at }) => x(at));
    const chosen = picked();
    const parts = marks.flatMap((mark) => [line(left, y(mark), width, y(mark), 'chart-grid'), text(left - em * 0.4, y(mark) + em * 0.3, write(mark), 'end', 'chart-name')]);
    if (near) parts.push(line(left, y(near.value), width, y(near.value), 'chart-limit'), near.text && text(width, y(near.value) - em * 0.35, near.text, 'end', 'chart-word'));
    if (chosen !== null) parts.push(line(places[chosen], top, places[chosen], floor, 'chart-cursor'));
    const dot = (index, r) => svg('circle', { cx: places[index], cy: y(points[index].value), r, class: 'chart-dot' });
    // The line is over the dots, so that many of them do not hide it.
    parts.push(points.map((_, index) => dot(index, points.length > 20 ? 3.5 : 4.5)),
      svg('polyline', { points: points.map(({ trend }, index) => `${places[index]},${y(trend)}`).join(' '), class: 'chart-trend' }),
      chosen !== null && dot(chosen, 6.5));
    parts.push(text(left, height - em * (isNarrow ? 1.5 : 0.3), ends[0], 'start', 'chart-name'), text(width, height - em * 0.3, ends[1], 'end', 'chart-name'));
    return svg('svg', { width, height, viewBox: `0 0 ${width} ${height}` }, parts);
  };
  const closest = (x) => places.reduce((best, place, index) => (Math.abs(place - x) < Math.abs(places[best] - x) ? index : best), 0);
  return canvas('chart-course', label, paint, (x) => pick(closest(x)));
}
