// Writing a meal down: a photo or a text, an optional note, one button.

import { ApiError } from './api.js';
import { confirmed, h, notice, sheet } from './dom.js';
import { clock, dayName, now } from './format.js';
import { reduced } from './picture.js';
import { dropDraft, keepDraft, leftDraft, send } from './queue.js';
import { whenFields } from './when.js';

const NOTE_CHARS = 500;

/** Opens the camera or the gallery; resolves to a file, or never. */
export function pickPhoto({ camera }) {
  return new Promise((resolve) => {
    const input = h('input', { type: 'file', accept: 'image/*', capture: camera && 'environment', hidden: true });
    // In the page, Safari could otherwise forget it while the camera is open.
    document.querySelector('body > input[type="file"]')?.remove();
    document.body.append(input);
    input.addEventListener('change', () => {
      input.remove();
      if (input.files[0]) resolve(input.files[0]);
    });
    input.click();
  });
}

/**
 * `date` is the day the person looks at, `today` the present one. Resolves to
 * whether the meal was written down.
 */
export function writePhoto(file, day) {
  const preparing = reduced(file).then((pictures) => keepDraft({ ...pictures, date: day.date }));
  return write({ ...day, preparing });
}

export const writeText = (day) => write({ ...day, preparing: null });

/** A photo that was taken, but the page went away before it was written down. */
export async function finishDraft(today) {
  const draft = await leftDraft();
  if (!draft || document.querySelector('dialog[open]')) return;
  await write({ date: draft.moment.date ?? today, today, preparing: Promise.resolve(draft) });
}

async function write({ date, today, preparing }) {
  const note = h('textarea', {
    id: 'note', rows: preparing ? 1 : 3, maxlength: NOTE_CHARS, enterkeyhint: 'done', required: !preparing, autofocus: !preparing,
    placeholder: preparing ? 'třeba: jen půlka, bez omáčky' : 'třeba: dva rohlíky s máslem',
  });
  let written = false;
  const error = h('p', { class: 'error', role: 'alert' });
  const picture = preparing && h('div', { class: 'capture-photo', 'aria-busy': 'true' }, 'Připravuju fotku…');
  let address = null;

  preparing?.then((draft) => {
    address = URL.createObjectURL(new Blob([draft.large], { type: 'image/jpeg' }));
    picture.replaceChildren(h('img', { src: address, alt: 'Vyfocené jídlo' }));
    picture.removeAttribute('aria-busy');
  }).catch((problem) => {
    picture.replaceChildren('Bez fotky');
    picture.removeAttribute('aria-busy');
    error.textContent = problem instanceof ApiError ? problem.message : 'Fotku se nepodařilo připravit.';
  });

  // The present needs no question; another day does, its time is not known.
  const present = date === today;
  let when = present ? null : whenFields({ date, time: now().time });
  const summary = present && h('p', { class: 'capture-when' },
    h('span', {}, `Dnes ${clock(now().time)}`),
    h('button', {
      type: 'button',
      class: 'link',
      onclick: () => {
        when = whenFields(now());
        summary.replaceWith(when.element);
        when.element.querySelector('input').focus();
      },
    }, 'Změnit čas'));

  await sheet(preparing ? 'Nové jídlo' : 'Co to bylo?', (close) => {
    const leave = async () => {
      if (!preparing) {
        close();
        return;
      }
      if (!await confirmed('Zahodit fotku?', 'Jídlo se nezapíše a fotka z aplikace zmizí.', 'Zahodit', 'Nechat')) return;
      close();
      await preparing.then(dropDraft, () => {});
    };
    const save = async () => {
      error.textContent = '';
      let draft = null;
      if (preparing) {
        try {
          draft = await preparing;
        } catch {
          return;
        }
      }
      const text = note.value.trim();
      const moment = when?.read() ?? now();
      const safe = await send({ draft, note: text, moment });
      written = true;
      close();
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo odešle.');
      else if (moment.date !== date) notice(`Zapsáno na ${dayName(moment.date, today).toLowerCase()}.`);
    };
    return h('form', { class: 'capture', onsubmit: save },
      picture,
      h('label', { for: 'note', class: preparing ? '' : 'visually-hidden' }, preparing ? 'Poznámka, když je potřeba' : 'Popis jídla'),
      note,
      summary || when.element,
      error,
      h('div', { class: 'actions' },
        h('button', { type: 'button', onclick: leave }, preparing ? 'Zahodit' : 'Zrušit'),
        h('button', { type: 'submit', class: 'primary' }, 'Zapsat')));
  }, { keep: true });
  if (address) URL.revokeObjectURL(address);
  return written;
}
