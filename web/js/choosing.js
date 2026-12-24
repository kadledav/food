// More packages in one photo: only the person knows which one is meant.

import { h, sheet } from './dom.js';
import { printed } from './format.js';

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
