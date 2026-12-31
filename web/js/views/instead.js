// A photo of a meal with a small barcode in it: was it of the product? Asked
// where the meal is, because only the person knows.

import { chooseCode } from '../choosing.js';
import { h } from '../dom.js';
import { startScan } from '../scans.js';

/** `found` {key, id, codes} is as from `productIn`, `moment` when it was eaten. */
export const productInstead = ({ key, id, codes }, { title, moment }) => h('button', {
  type: 'button', class: 'link', 'data-focus': `product-${key}`,
  onclick: async () => {
    const barcode = codes.length === 1 ? codes[0] : await chooseCode(codes);
    if (!barcode) return;
    const { key: scan } = await startScan({ barcode, moment, replaces: { key, id, title, moment } });
    location.hash = `#/scan/${scan}`;
  },
}, codes.length === 1 ? 'Ukázat výrobek' : 'Vybrat výrobek');
