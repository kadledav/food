// More packages in one photo: only the person knows which one is meant.

import { h, sheet } from './dom.js';

/** The digits in the groups in which they are printed under the bars. */
const printed = (code) => (code.length === 13 ? [code.slice(0, 1), code.slice(1, 7), code.slice(7)] : [code.slice(0, 4), code.slice(4)]).join(' ');

/** Resolves to one of `codes`, or null. */
export async function chooseCode(codes) {
  let chosen = null;
  await sheet('Který je to kód?', (close) => [
    h('p', {}, 'Na fotce je jich víc. Vyber podle čísel pod čarami, nebo vyfoť jen jeden obal.'),
    codes.map((code) => h('button', { type: 'button', onclick: () => { chosen = code; close(); } }, printed(code))),
    h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
  ].flat());
  return chosen;
}
