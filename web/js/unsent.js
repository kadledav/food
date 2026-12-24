// Pictures that only this phone has yet.

import { h, icon } from './dom.js';
import { answered, queue, unsent } from './queue.js';

const addresses = new Map();

/** A small picture of a job of the queue, or a mark of what it is. */
export function unsentThumbnail({ key, small, barcode }) {
  if (!small) return h('span', { class: 'thumbnail' }, icon(barcode ? 'barcode' : 'write'));
  if (!addresses.has(key)) addresses.set(key, URL.createObjectURL(new Blob([small], { type: 'image/jpeg' })));
  return h('img', { class: 'thumbnail', src: addresses.get(key), alt: '', width: 72, height: 72 });
}

queue.addEventListener('change', () => {
  const kept = new Set([...unsent('meal', 'question', 'scan', 'again', 'recipe'), ...answered('scan')].map(({ key }) => key));
  for (const [key, address] of addresses) {
    if (kept.has(key)) continue;
    URL.revokeObjectURL(address);
    addresses.delete(key);
  }
});
