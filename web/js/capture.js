// Taking a meal or a question down: a photo or a text, an optional note, one
// button.

import { ApiError } from './api.js';
import { confirmed, h, notice, sheet } from './dom.js';
import { clock, dayName, now } from './format.js';
import { reduced } from './picture.js';
import { dropDraft, keepDraft, leftDraft, send } from './queue.js';
import { whenFields } from './when.js';

const NOTE_CHARS = 500;

const WORDS = {
  meal: {
    title: { photo: 'Nové jídlo', text: 'Co to bylo?' },
    example: { photo: 'třeba: jen půlka, bez omáčky', text: 'třeba: dva rohlíky s máslem' },
    label: 'Popis jídla',
    button: 'Zapsat',
    discard: 'Jídlo se nezapíše a fotka z aplikace zmizí.',
    unsafe: 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo odešle.',
  },
  question: {
    title: { photo: 'Můžu tohle?', text: 'Můžu tohle?' },
    example: { photo: 'třeba: s tatarkou', text: 'třeba: svíčková se šesti knedlíky' },
    label: 'Na co se ptáš',
    button: 'Zjistit',
    discard: 'Dotaz se neodešle a fotka z aplikace zmizí.',
    unsafe: 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se dotaz odešle.',
  },
};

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
 * `kind` is `meal` or `question`, `date` the day the person looks at, `today`
 * the present one. Resolves to {kind, key} of what was handed over for
 * sending, or null.
 */
export function capturePhoto(file, { kind, date, today }) {
  const preparing = reduced(file).then((pictures) => keepDraft({ ...pictures, kind, date }));
  return capture({ kind, date, today, preparing });
}

export const captureText = ({ kind, date, today }) => capture({ kind, date, today, preparing: null });

/** A photo that was taken, but the page went away before it was handed over. */
export async function finishDraft(today) {
  const draft = await leftDraft();
  if (!draft || document.querySelector('dialog[open]')) return null;
  return capture({ kind: draft.kind, date: draft.moment.date ?? today, today, preparing: Promise.resolve(draft) });
}

async function capture({ kind, date, today, preparing }) {
  const words = WORDS[kind];
  const way = preparing ? 'photo' : 'text';
  const note = h('textarea', {
    id: 'note', rows: preparing ? 1 : 3, maxlength: NOTE_CHARS, enterkeyhint: 'done', required: !preparing, autofocus: !preparing,
    placeholder: words.example[way],
  });
  let taken = null;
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

  const when = kind === 'meal' ? moment(date, today) : null;

  await sheet(words.title[way], (close) => {
    const leave = async () => {
      if (!preparing) {
        close();
        return;
      }
      if (!await confirmed('Zahodit fotku?', words.discard, 'Zahodit', 'Nechat')) return;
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
      const at = when?.read();
      const { key, safe } = await send({ kind, note: note.value.trim(), moment: at }, draft);
      taken = { kind, key };
      close();
      if (!safe) notice(words.unsafe);
      else if (at && at.date !== date) notice(`Zapsáno na ${dayName(at.date, today).toLowerCase()}.`);
    };
    return h('form', { class: 'capture', onsubmit: save },
      picture,
      h('label', { for: 'note', class: preparing ? '' : 'visually-hidden' }, preparing ? 'Poznámka, když je potřeba' : words.label),
      note,
      when ? when.element : h('p', { class: 'hint' }, 'Do jídelníčku se zatím nic nezapíše.'),
      error,
      h('div', { class: 'actions' },
        h('button', { type: 'button', onclick: leave }, preparing ? 'Zahodit' : 'Zrušit'),
        h('button', { type: 'submit', class: 'primary' }, words.button)));
  }, { keep: true });
  if (address) URL.revokeObjectURL(address);
  return taken;
}

/** The present needs no question; another day does, its time is not known. */
function moment(date, today) {
  if (date !== today) return whenFields({ date, time: now().time });
  let fields = null;
  const element = h('div', {}, h('p', { class: 'capture-when' },
    h('span', {}, `Dnes ${clock(now().time)}`),
    h('button', {
      type: 'button',
      class: 'link',
      onclick: () => {
        fields = whenFields(now());
        element.replaceChildren(fields.element);
        element.querySelector('input').focus();
      },
    }, 'Změnit čas')));
  return { element, read: () => fields?.read() ?? now() };
}
