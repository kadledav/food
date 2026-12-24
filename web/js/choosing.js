// More packages in one photo: only the person knows which one is meant.

import { h, sheet } from './dom.js';
import { printed } from './format.js';
import { nameOf } from './packages.js';

/** Resolves to one of `codes`, or null. */
export async function chooseCode(codes) {
  let chosen = null;
  await sheet('Který je to kód?', (close) => [
    h('p', {}, 'Na fotce je jich víc. Vyber ten svůj, nebo vyfoť jen jeden obal.'),
    // By the name when it was here before, else by the digits under the lines.
    codes.map((code) => [nameOf(code), code]).map(([name, code]) => h('button', { type: 'button', class: name && 'two-lines', onclick: () => { chosen = code; close(); } },
      name && h('strong', {}, name), name ? h('small', {}, printed(code)) : printed(code))),
    h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
  ].flat());
  return chosen;
}
