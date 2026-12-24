// Taking a meal or a question down: a photo or a text, an optional note, one
// button. What is filled in is kept in the phone all the time. A meal from the
// camera is written at once: what it was and when is known then.

import { ApiError } from './api.js';
import { isOfShop } from './barcode.js';
import { chooseCode } from './choosing.js';
import { cancel, confirmed, fill, h, notice, onLeaving, sheet } from './dom.js';
import { momentOf, now, onDay } from './format.js';
import { reduced } from './picture.js';
import { dropDraft, keepDraft, leftDraft, send } from './queue.js';
import { scanOf, startScan, toCapture } from './scans.js';
import { codesInImage } from './scanning.js';
import { takenAt } from './taken.js';
import { takenOffer, whenChoice } from './when.js';

const NOTE_CHARS = 500;
/** So long after the last letter the note is kept. */
const PAUSE_MS = 250;
/** A photo older than this was probably not taken for the present meal. */
const FRESH_MS = 15 * 60_000;
/** For so long a barcode is looked for in a photo. */
const CODE_MS = 700;
/** A code so long, of the width of the photo, is what the photo was taken for. A smaller one may just lie beside the plate. */
const SUBJECT = 1 / 3;

const WORDS = {
  meal: {
    title: { photo: 'Nové jídlo', text: 'Co to bylo?' },
    example: { photo: 'třeba: jen půlka, bez omáčky', text: 'třeba: dva rohlíky s máslem' },
    label: 'Popis jídla',
    button: 'Zapsat',
    busy: 'Zapisuju…',
    noPhoto: 'Bez fotky napiš aspoň, co to bylo.',
    discard: { photo: 'Jídlo se nezapíše a fotka z aplikace zmizí.', text: 'Jídlo se nezapíše a text zmizí.' },
    unsafe: 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo odešle.',
  },
  question: {
    title: { photo: 'Můžu tohle?', text: 'Můžu tohle?' },
    example: { photo: 'třeba: s tatarkou', text: 'třeba: svíčková se šesti knedlíky' },
    label: 'Na co se ptáš',
    button: 'Zjistit',
    busy: 'Ukládám…',
    noPhoto: 'Bez fotky napiš aspoň, na co se ptáš.',
    discard: { photo: 'Dotaz se neodešle a fotka z aplikace zmizí.', text: 'Dotaz se neodešle a text zmizí.' },
    unsafe: 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se dotaz odešle.',
  },
};

/** Opens the camera or the gallery; resolves to a file, or never. */
export function pickPhoto({ camera }) {
  return new Promise((resolve) => {
    const input = h('input', { type: 'file', id: 'picked-photo', accept: 'image/*', capture: camera && 'environment', hidden: true });
    // In the page, Safari could otherwise forget it while the camera is open.
    document.getElementById('picked-photo')?.remove();
    // What is under an open sheet cannot be used.
    ([...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body).append(input);
    // While it is in the page, `version` knows that the camera is open.
    input.addEventListener('cancel', () => input.remove());
    input.addEventListener('change', () => {
      input.remove();
      if (input.files[0]) resolve(input.files[0]);
    });
    input.click();
  });
}

/**
 * `kind` is `meal` or `question`, `date` the day the person looks at. Resolves
 * to {kind, key, date} of what was handed over for sending, or null. The kind
 * is `scan` when the photo was of a barcode: the product comes first then, unless
 * the person has begun to fill in the form. A small code is only mentioned there.
 * What was just photographed for a meal of today needs no form.
 *
 * The form stays until the screen of the product covers it, and its button means
 * all that time what it says: then `instead` of the scan resolves to what was
 * handed over after all.
 */
export const capturePhoto = (file, { kind, date, camera }) => (kind === 'meal' && camera && date === now().date
  ? inTurn(writePhoto(file)) : capture({ kind, way: 'photo', moment: startOf(date), file, camera }));

export const captureText = ({ kind, date }) => capture({ kind, way: 'text', moment: startOf(date) });

/**
 * What was filled in, but the page went away before it was handed over. For a
 * meal written by hand resolves to {kind: 'hand', date}, it has its own screen.
 * `analyses`: is there a model for the other ones?
 */
export async function finishDraft(analyses) {
  if (document.querySelector('dialog[open]')) return null;
  // What was thrown away just now is still being cleared away.
  await last;
  const draft = await leftDraft('meal', 'question') ?? await leftDraft('hand');
  if (!draft || document.querySelector('dialog[open]')) return null;
  if (draft.kind === 'hand') return { kind: 'hand', date: draft.content.when.date };
  if (!analyses) return null;
  return resume(draft);
}

function resume(draft) {
  const { kind, moment, small, created } = draft;
  // Version 0.1.0 kept only the day. The photo was taken when the draft was made.
  const began = momentOf(created);
  const known = !moment.date ? now() : !moment.time && !moment.meal && moment.date === began.date ? began : moment;
  return capture({ kind, way: small ? 'photo' : 'text', moment: known, draft });
}

/** The present is known; at what time something was eaten on another day is not. */
const startOf = (date) => (date === now().date ? now() : { date });

/** Ends when the last form is closed and its draft handed over or gone. */
let last = Promise.resolve();
const capture = (what) => inTurn(fillIn(what));
function inTurn(taken) {
  last = taken.then(() => {}, () => {});
  return taken;
}

/** The codes of products in a photo: `subject` is the one it was taken of, if any. */
function productsOf(found) {
  const products = found.filter(({ code }) => !isOfShop(code));
  return { codes: products.map(({ code }) => code), subject: products.length === 1 && products[0].share >= SUBJECT ? products[0].code : null };
}

/** Both pictures as they are kept. */
const stored = async ({ small, large }) => ({ small: await small.arrayBuffer(), large: await large.arrayBuffer() });

/** Writes the meal without a word; only a photo that cannot be used gets the form, which says why. */
async function writePhoto(file) {
  const moment = now();
  let looking = null;
  let pictures;
  try {
    pictures = await stored(await reduced(file, (image) => { looking = codesInImage(image, CODE_MS); }));
  } catch (problem) {
    if (!(problem instanceof ApiError)) console.error(problem);
    return fillIn({ kind: 'meal', way: 'photo', moment, file, camera: true });
  }
  // Until it is known what is on it, it is kept as if the form was open.
  const draft = await keepDraft({ kind: 'meal', note: '', moment, taken: null, ...pictures });
  const { subject, codes } = productsOf(await looking);
  if (subject) {
    const { key } = await startScan({ barcode: subject, moment, from: 'meal', note: '' }, draft);
    return { kind: 'scan', key };
  }
  // A small code may be all that there is to say about it, but only the person knows.
  const { key, safe } = await send({ kind: 'meal', note: '', moment, codes }, draft);
  if (!safe) notice(WORDS.meal.unsafe);
  return { kind: 'meal', key, date: moment.date };
}

async function fillIn({ kind, way, moment, file = null, camera = false, draft = null }) {
  const words = WORDS[kind];
  const note = h('textarea', {
    id: 'note', rows: way === 'photo' ? 1 : 3, maxlength: NOTE_CHARS, enterkeyhint: 'done', autofocus: way === 'text',
    placeholder: words.example[way],
  });
  note.value = draft?.note ?? '';
  const when = kind === 'meal' ? whenChoice(moment) : null;
  const error = h('p', { class: 'error', role: 'alert' });
  const picture = h('div', { class: 'capture-photo' });
  const offer = h('div', {});
  const product = h('div', {});
  /** Has the person done anything with the form? Then nothing replaces it. */
  let touched = draft !== null;
  let pictures = draft?.small ? { small: draft.small, large: draft.large } : null;
  /** When the photo from the gallery was taken, if it was some time ago. */
  let at = draft?.taken ?? null;
  let taken = null;
  /** The codes of products in the photo, once it was looked through. */
  let found = Promise.resolve([]);
  /** Is it just being handed over? One draft goes one way only. */
  let leaves = false;
  /** From then on the draft belongs to what it was handed over to. */
  let sealed = false;

  // One change of the draft after another, so that the last one stays.
  let keeping = Promise.resolve();
  let timer = 0;
  const written = () => note.value.trim() !== '';
  const keepNow = () => {
    clearTimeout(timer);
    if (sealed) return keeping;
    keeping = keeping.then(async () => {
      if (sealed) return;
      if (pictures || written()) draft = await keepDraft({ kind, note: note.value, moment: when?.state() ?? {}, small: null, large: null, taken: at, ...pictures }, draft);
      else if (draft) await drop();
    });
    return keeping;
  };
  /** Keeps all that is filled in and nothing more. */
  const seal = async () => {
    let last;
    do {
      last = keepNow();
      await last;
    } while (last !== keeping);
    sealed = true;
  };
  const drop = async () => {
    const old = draft;
    draft = null;
    if (old) await dropDraft(old);
  };
  const keepSoon = () => {
    clearTimeout(timer);
    timer = setTimeout(keepNow, PAUSE_MS);
  };

  let address = null;
  const release = () => { if (address) URL.revokeObjectURL(address); };
  const show = () => {
    release();
    address = URL.createObjectURL(new Blob([pictures.large], { type: 'image/jpeg' }));
    fill(picture, h('img', { src: address, alt: 'Vybraná fotka' }));
  };
  /** A photo that cannot be used leaves its reason and the way to another one. */
  const take = async (chosen, fromCamera) => {
    picture.setAttribute('aria-busy', 'true');
    fill(picture, 'Připravuju fotku…');
    fill(offer);
    error.textContent = '';
    fill(product);
    found = Promise.resolve([]);
    try {
      let looking = null;
      pictures = await stored(await reduced(chosen, (image) => { looking = codesInImage(image, CODE_MS); }));
      show();
      const known = when && !fromCamera ? await takenAt(chosen) : null;
      at = known && Date.now() - new Date(`${known.date}T${known.time}`) > FRESH_MS ? known : null;
      offerTime();
      keepNow();
      const products = looking.then(productsOf);
      found = products.then(({ codes }) => codes);
      products.then(({ codes, subject }) => { if (codes.length > 0) offerProduct(codes, chosen, subject !== null); });
    } catch (problem) {
      if (!(problem instanceof ApiError)) console.error(problem);
      pictures = null;
      fill(picture, h('div', { class: 'capture-failed' },
        h('p', { role: 'alert' }, problem instanceof ApiError ? problem.message : 'Fotku se nepodařilo připravit.'),
        h('button', { type: 'button', onclick: () => { pickPhoto({ camera: false }).then((another) => { latest = another; preparing = take(another, false); }); } }, 'Vybrat jinou fotku')));
    } finally {
      picture.removeAttribute('aria-busy');
    }
  };
  const offerTime = () => {
    fill(offer, when && takenOffer(at, when.state(), (time) => { when.use(time); fill(offer); keepSoon(); }));
  };
  let latest = file;
  /**
   * The product instead of the form: the photo goes along, for the way back.
   * With `isOwnIdea` nobody asked for it, so it does not come once the person
   * has touched the form. Resolves to whether it comes.
   */
  let turnInto = () => {};
  const offerProduct = async (codes, from, isSubject = false) => {
    if (taken || from !== latest) return;
    if (isSubject && !touched && await turnInto(codes[0], { isOwnIdea: true })) return;
    const show = async () => {
      const barcode = codes.length === 1 ? codes[0] : await chooseCode(codes);
      if (barcode) turnInto(barcode);
    };
    fill(product, h('p', { class: 'capture-when' },
      h('span', {}, codes.length === 1 ? 'Na fotce je čárový kód' : 'Na fotce je víc čárových kódů'),
      h('button', { type: 'button', class: 'link', onclick: show }, codes.length === 1 ? 'Ukázat výrobek' : 'Vybrat výrobek')));
  };
  let preparing = Promise.resolve();
  if (file) preparing = take(file, camera);
  else if (pictures) {
    show();
    offerTime();
  }
  if (draft?.barcode) offerProduct([draft.barcode], latest);

  const shown = new AbortController();
  onLeaving(keepNow, shown.signal);
  document.addEventListener('newday', () => when?.renew(), { signal: shown.signal });

  /** The product takes the place of the form, which stays until its screen is there: today must not get under the finger. */
  let replace;
  const replaced = new Promise((resolve) => { replace = resolve; });
  const closed = sheet(words.title[way], (close, leave) => {
    /** The person wants what the button says while the product is on its way. */
    let insist = () => {};
    // By the time the finger is up the button may be gone.
    const submit = h('button', { type: 'submit', class: 'primary', onpointerdown: () => insist() }, words.button);
    const leaving = cancel(leave);
    const save = async () => {
      insist();
      if (leaves) return;
      leaves = true;
      error.textContent = '';
      submit.textContent = words.busy;
      submit.setAttribute('aria-busy', 'true');
      try {
        await preparing;
        if (!pictures && !written()) throw new ApiError(way === 'photo' ? words.noPhoto : 'Nejdřív něco napiš.', 422);
        const eaten = when?.read();
        // Nobody has seen what is on it yet, so the day offers the product.
        const codes = kind === 'meal' ? await found : [];
        await seal();
        const { key, safe } = await send({ kind, note: note.value.trim(), moment: eaten, ...(kind === 'meal' && { codes }) }, draft);
        draft = null;
        taken = { kind, key, date: eaten?.date };
        close();
        if (!safe) notice(words.unsafe);
        else if (eaten && eaten.date !== moment.date) notice(`Zapsáno ${onDay(eaten.date, now().date)}.`);
      } catch (problem) {
        if (!(problem instanceof ApiError)) throw problem;
        error.textContent = problem.message;
        if (!pictures && !written()) note.focus();
      } finally {
        leaves = false;
        sealed = taken !== null;
        submit.textContent = words.button;
        submit.removeAttribute('aria-busy');
      }
    };
    const canRead = () => {
      try {
        when?.read();
        return true;
      } catch (problem) {
        if (!(problem instanceof ApiError)) throw problem;
        return false;
      }
    };
    turnInto = async (barcode, { isOwnIdea = false } = {}) => {
      if (leaves) return false;
      leaves = true;
      let isInsisted = false;
      insist = () => { isInsisted = true; };
      /** It is the form again. */
      const stay = () => {
        insist = () => {};
        leaves = false;
        sealed = false;
        if (isInsisted) return save();
      };
      await seal();
      if (!draft || isInsisted || (isOwnIdea && touched)) {
        stay();
        return false;
      }
      const { key } = await startScan({ barcode, moment: when?.state() ?? moment, from: kind, note: note.value }, draft);
      if (isInsisted) {
        draft = await toCapture(scanOf(key));
        stay();
        return false;
      }
      draft = null;
      const instead = new Promise((resolve) => {
        insist = async () => {
          // The product asks when it was too.
          if (isInsisted || !canRead()) return;
          isInsisted = true;
          draft = await toCapture(scanOf(key));
          await stay();
          resolve(taken);
        };
      });
      taken = { kind: 'scan', key, instead };
      // From now on it is no unfinished photo, so the next screen closes it.
      element.classList.add('replaced');
      for (const part of [note, when?.element, offer, product, leaving]) if (part) part.inert = true;
      replace();
      return true;
    };
    const touch = () => { touched = true; };
    const element = h('form', { class: 'capture', onsubmit: save, oninput: keepSoon, onchange: keepSoon, onpointerdown: touch, onkeydown: touch },
      way === 'photo' && picture,
      h('label', { for: 'note', class: way === 'photo' ? '' : 'visually-hidden' }, way === 'photo' ? 'Poznámka, když je potřeba' : words.label),
      note,
      when ? when.element : h('p', { class: 'hint' }, 'Do jídelníčku se zatím nic nezapíše.'),
      offer,
      product,
      error,
      // Next to it, not under it: the button must not move away from the place that the product leaves for it.
      h('div', { class: 'actions' }, leaving, submit));
    return element;
  }, {
    mayLeave: async () => {
      if (taken) return true;
      const withPhoto = pictures || picture.hasAttribute('aria-busy');
      if (!withPhoto && !written()) return true;
      return withPhoto
        ? confirmed('Zahodit fotku?', words.discard.photo, 'Zahodit', 'Nechat')
        : confirmed('Zahodit text?', words.discard.text, 'Zahodit', 'Nechat');
    },
  });
  await Promise.race([closed, replaced]);
  shown.abort();
  clearTimeout(timer);
  release();
  if (!taken) {
    await preparing;
    await keeping;
    await drop();
  }
  return taken;
}
