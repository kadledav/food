// Pieces that more screens show: the butter, a state, a picture.

import { photoAddress } from './api.js';
import { h, icon } from './dom.js';
import { grams, gramsLeft, number, tied } from './format.js';

/** A round step that cuts the limit into three to six parts. */
const step = (limit) => [1, 2, 5, 10, 20, 25, 50, 100].find((size) => limit / size <= 6) ?? 100;

/**
 * The day's fat as a stick of butter with a scale in grams, like the one on
 * its wrapper: what is left of it is what may still be eaten. `slice` marks
 * the piece that one meal took. Decorative, the same is always said in words.
 */
export function butter({ limits, left }, slice = 0) {
  const share = (value) => `${Math.min(100, (value / limits.day) * 100)}%`;
  const size = step(limits.day);
  const marks = Array.from({ length: Math.floor(limits.day / size) + 1 }, (_, index) => index * size)
    // The last one belongs to the end of the stick.
    .filter((mark) => mark === 0 || limits.day - mark >= size / 2);
  const place = (element, start) => {
    element.style.left = share(start);
    return element;
  };
  const block = h('div', { class: 'butter-left', hidden: left <= 0 });
  block.style.width = share(left);
  const cut = slice > 0 && left < limits.day && place(h('div', { class: 'butter-slice' }), left);
  if (cut) cut.style.width = share(Math.min(slice, limits.day - left));
  return h('div', { class: 'butter', 'aria-hidden': 'true' },
    h('div', { class: 'butter-stick' },
      cut,
      block,
      marks.slice(1).map((mark) => place(h('i', { class: mark < left ? 'on' : '' }), mark))),
    h('div', { class: 'butter-scale' },
      [...marks, limits.day].map((mark) => place(h('span', {}, number(mark)), mark))));
}

/** The state of an entry without a verdict, in the same shape. */
export const status = (name, text) => h('p', { class: `verdict ${name}` }, icon(name), h('span', {}, text));

/** A small picture of an entry, or a mark that it was written. */
export function thumbnail(entry) {
  const photo = entry.analysis?.photo;
  if (!photo) return h('span', { class: 'thumbnail' }, icon('write'));
  return h('img', { class: 'thumbnail', src: photoAddress(photo, 'small'), alt: '', width: 72, height: 72 });
}

/** What to call an entry before the model names it. */
export const title = ({ title: name, analysis }) => tied(name || analysis?.note || (analysis?.photo ? 'Jídlo z fotky' : 'Jídlo'));

/** What is left of the day, or how much over it is, also as shown. */
export function balance({ limits, eaten, left }) {
  const over = eaten > limits.day;
  const amount = over ? eaten - limits.day : left;
  return { over, amount, text: over ? grams(amount) : gramsLeft(amount) };
}

