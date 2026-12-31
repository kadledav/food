// The bar under the thumb: one tap to the camera, for a meal and for a
// question. The other ways are behind "Jinak".

import { dayAddress, shownDay } from '../address.js';
import { capturePhoto, captureText, finishDraft, isAtOnce, pickPhoto, pickPhotos } from '../capture.js';
import { addPhotos } from '../batch.js';
import { cancel, h, icon, sheet } from '../dom.js';
import { now, number, plural } from '../format.js';
import { quick } from '../repertoire.js';
import { askWeight } from '../weight.js';
import { againRow } from './again.js';
import { askFeeling } from './feeling.js';
import { scanCode } from './scanner.js';

/** How many of the usual meals are one tap away; more would push the rest off the screen. */
const OFFERED = 3;

/** Others may have eaten from the pot too, so only what the diary knows. */
const potWords = ({ left }) => left > 0 && h('small', {}, `Načatý hrnec, podle zápisů ještě ${Number.isInteger(left) ? plural(left, 'porce', 'porce', 'porcí') : `${number(left)}\u00a0porce`}`);

function follow(taken) {
  if (taken?.kind === 'question') location.hash = `#/questions/${taken.key}`;
  else if (taken?.kind === 'scan') location.hash = `#/scan/${taken.key}`;
  else if (taken?.kind === 'hand') location.hash = `#/new-entry/${taken.date}`;
  else if (taken?.kind === 'photos') location.hash = '#/photos';
  // The day where it was written, so that it does not seem to be lost.
  else if (taken && taken.date !== shownDay()) location.hash = dayAddress(taken.date);
  // A new meal is the first one of the list.
  else if (taken) scrollTo({ top: 0, behavior: 'instant' });
}

export const continueDraft = (analyses) => finishDraft(analyses).then(follow);

/**
 * A photo of the meal instead of the scan on whose screen it was asked for.
 * `done` is called when it was handed over, then comes the day where it stands.
 */
export async function photographInstead(date, done) {
  const file = await pickPhoto({ camera: true });
  const taken = await capturePhoto(file, { kind: 'meal', date, camera: true });
  if (!taken) return;
  await done();
  if (taken.kind === 'scan') follow(taken);
  else location.replace(dayAddress(taken.date));
}

/**
 * `available`: is there a model that would look at a photo? `isOff`: there is,
 * but an administrator lets this account ask nothing; a place that is used to
 * be there says so instead of vanishing.
 */
export function capturing(date, { available: analyses, isOff }) {
  const photo = (kind, camera) => () => {
    // The picker may never answer, so the button must not wait for it.
    pickPhotos({ camera, many: kind === 'meal' && !camera }).then((files) => {
      const [file] = files;
      if (files.length > 1) {
        addPhotos(files, date);
        follow({ kind: 'photos' });
        return;
      }
      const what = { kind, date, camera };
      const taken = capturePhoto(file, what).then(follow);
      if (isAtOnce(what)) busyWith(taken, kind);
    });
  };
  /** Making the photo ready takes a moment, and then nothing else says that something is going on. */
  const names = { meal: 'Vyfotit', question: 'Můžu tohle?' };
  const labels = { meal: h('span', {}, names.meal), question: h('span', {}, names.question) };
  const busyWith = async (work, kind) => {
    labels[kind].textContent = kind === 'meal' ? 'Zapisuju…' : 'Posílám…';
    await work.finally(() => { labels[kind].textContent = names[kind]; });
  };
  const text = (kind) => { captureText({ kind, date }).then(follow); };

  /** What is looked for the least is on top, what is written the most under the thumb. */
  const others = () => sheet(analyses ? 'Jinak' : 'Zapsat jídlo', (close) => {
    const way = (mark, name, open) => h('button', { type: 'button', onclick: () => { close(); open(); } }, icon(mark), name);
    const ways = (kind, title, { more = null, others: rest = [] } = {}) => h('section', { class: 'ways' },
      h('div', { class: 'heading' }, h('h3', { id: `ways-${kind}` }, title), more),
      h('div', { class: rest.length > 0 ? 'actions ways-many' : 'actions', role: 'group', 'aria-labelledby': `ways-${kind}` },
        way('gallery', 'Galerie', photo(kind, false)),
        way('write', 'Napsat', () => text(kind)),
        rest));
    /** For who has only the name, or nothing in the hand at all. */
    const byName = way('search', 'Hledat', () => { location.hash = `#/again/${date}/search`; });
    const code = way('barcode', 'Čárový kód', () => { scanCode(date).then(follow); });
    const usual = quick(now().time, OFFERED);
    return [
      h('div', { class: 'ways-more' },
        h('button', { type: 'button', class: 'link', onclick: () => { close(); return askWeight(); } }, 'Zapsat váhu'),
        h('button', { type: 'button', class: 'link', onclick: () => { close(); return askFeeling(date); } }, 'Potíže'),
        analyses && h('a', { class: 'button link', href: '#/questions' }, 'Minulé dotazy')),
      analyses && ways('question', 'Můžu tohle?'),
      analyses ? ways('meal', 'Nové jídlo', { more: h('a', { class: 'button link', href: '#/recipes/new' }, 'Nový recept'), others: [byName, code] }) : h('div', { class: 'actions ways-many' }, byName, code),
      h('section', { class: 'ways' },
        h('div', { class: 'heading' },
          h('h3', { id: 'ways-again' }, 'Znovu'),
          // Only today has something left.
          date === now().date && h('a', { class: 'button link', href: '#/suggestions' }, 'Co si dát')),
        usual.length > 0 && h('ul', { class: 'again-list', 'aria-labelledby': 'ways-again' }, usual.map((meal) => h('li', {}, againRow(meal, date, close, { more: potWords(meal) })))),
        h('div', { class: 'actions' },
          h('a', { class: 'button', href: `#/again/${date}` }, usual.length > 0 ? 'Další jídla' : 'Co jím často'),
          h('a', { class: 'button', href: `#/new-entry/${date}` }, 'Zapsat ručně'))),
    ].filter(Boolean);
  }, { crossed: true, beside: h('a', { class: 'button link', href: '#/help' }, 'Nápověda') });

  /** What is there instead of a photo. */
  const explain = () => sheet('Fotky jsou vypnuté', (close) => [
    h('p', {}, 'Rozbory přes AI má tvůj účet vypnuté, zapnout je může správce.'),
    h('p', {}, 'Jídlo najdeš podle názvu nebo čárového kódu, nebo ho zapíšeš ručně či z\u00a0toho, co už v\u00a0deníku bylo.'),
    h('button', { type: 'button', class: 'primary', onclick: () => { close(); others(); } }, 'Zapsat jídlo'),
    cancel(close),
  ]);

  const write = (isMain) => h('button', { type: 'button', class: isMain ? 'primary' : 'button', onclick: others }, icon('write'), 'Zapsat jídlo');
  if (isOff) return h('div', { class: 'bar without-photos' },
    h('button', { type: 'button', class: 'off', onclick: explain }, icon('camera'), h('span', {}, 'Vyfotit', h('small', {}, 'vypnuto'))),
    write(true));
  if (!analyses) return h('div', { class: 'bar' }, write(false));
  return h('div', { class: 'bar capture-bar', role: 'group', 'aria-label': 'Zapsat jídlo nebo se zeptat' },
    h('button', { type: 'button', class: 'primary', onclick: photo('meal', true) }, icon('camera'), labels.meal),
    h('button', { type: 'button', class: 'ask', onclick: photo('question', true) }, icon('ask'), labels.question),
    h('button', { type: 'button', class: 'side', onclick: others }, icon('more'), 'Jinak'));
}
