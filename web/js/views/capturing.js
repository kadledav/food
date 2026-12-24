// The bar under the thumb: one tap to the camera, for a meal and for a
// question. The other ways are behind "Jinak".

import { dayAddress, shownDay } from '../address.js';
import { capturePhoto, captureText, finishDraft, pickPhoto } from '../capture.js';
import { h, icon, sheet } from '../dom.js';

function follow(taken) {
  if (taken?.kind === 'question') location.hash = `#/dotaz/${taken.key}`;
  // The day where it was written, so that it does not seem to be lost.
  else if (taken && taken.date !== shownDay()) location.hash = dayAddress(taken.date);
  // A new meal is the first one of the list.
  else if (taken) scrollTo({ top: 0, behavior: 'instant' });
}

export const continueDraft = () => finishDraft().then(follow);

export function capturing(date) {
  const photo = (kind, camera) => () => {
    // The picker may never answer, so the button must not wait for it.
    pickPhoto({ camera }).then((file) => capturePhoto(file, { kind, date, camera })).then(follow);
  };
  const text = (kind) => { captureText({ kind, date }).then(follow); };

  const others = () => sheet('Jinak', (close) => {
    const ways = (kind, title) => h('section', { class: 'ways' },
      h('h3', { id: `ways-${kind}` }, title),
      h('div', { class: 'actions', role: 'group', 'aria-labelledby': `ways-${kind}` },
        h('button', { type: 'button', onclick: () => { close(); photo(kind, false)(); } }, icon('gallery'), 'Galerie'),
        h('button', { type: 'button', onclick: () => { close(); text(kind); } }, icon('write'), 'Napsat')));
    return [
      ways('meal', 'Zapsat jídlo'),
      ways('question', 'Můžu tohle?'),
      h('a', { class: 'ways-history', href: '#/dotazy' }, 'Minulé dotazy'),
      h('button', { type: 'button', onclick: close }, 'Zavřít'),
    ];
  });

  return h('div', { class: 'bar capture-bar', role: 'group', 'aria-label': 'Zapsat jídlo nebo se zeptat' },
    h('button', { type: 'button', class: 'primary', onclick: photo('meal', true) }, icon('camera'), 'Vyfotit'),
    h('button', { type: 'button', class: 'ask', onclick: photo('question', true) }, icon('ask'), 'Můžu tohle?'),
    h('button', { type: 'button', class: 'side', onclick: others }, icon('more'), 'Jinak'));
}
