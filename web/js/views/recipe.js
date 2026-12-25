// A new recipe: a sentence, a pasted text or a photo, then one look at what was
// read, and it is among the own meals.

import * as api from '../api.js';
import { pickPhoto } from '../capture.js';
import { confirmed, fill, h, icon, notice, onLeaving } from '../dom.js';
import { field, form, tooLong } from '../form.js';
import { status } from '../parts.js';
import { dropDraft, keepDraft, leftDraft, queue, ready, tryAgain } from '../queue.js';
import { followRecipes, keepChanges, readAgain, readRecipe, recipeName, recipeOf, recipeState, recipes, saveRecipe, throwRecipe } from '../recipes.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
import { unsentThumbnail } from '../unsent.js';
import { editor, keepWritten, prepare } from './editor.js';

/** The server takes no longer text. */
const LONGEST = 3000;
const PAUSE_MS = 250;
const NO_ROOM = 'Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se recept odešle.';

const SAID = { waiting: 'Čeká na signál, pak se přečte', reading: 'Čte se recept', failed: 'Recept se nepodařilo přečíst', read: 'Přečtený, zkontroluj a\u00a0ulož' };
const MARKS = { waiting: 'sending', reading: 'waiting', failed: 'missing', read: 'missing' };

/** Recipes that are not among the meals yet, as rows of a list. */
export const recipeRows = () => recipes().map((job) => {
  const { state } = recipeState(job);
  return h('li', {}, h('a', { class: 'meal', href: `#/recept/${job.key}`, 'data-focus': `recipe-${job.key}` },
    unsentThumbnail(job),
    h('span', { class: 'meal-text' }, h('strong', { class: 'meal-title' }, recipeName(job)), status(MARKS[state], SAID[state]))));
});
/** Changes whenever the rows would. */
export const recipesShape = () => recipes().map((job) => [job.key, recipeName(job), recipeState(job).state]);

export async function newRecipe({ session, signal }) {
  const { analyses } = session();
  let draft = await leftDraft('recipe');
  const note = h('textarea', { id: 'recipe-text', class: 'long', rows: 6,
    placeholder: 'třeba: Kuřecí rizoto pro 4: 400 g kuřecích prsou, 250 g rýže, 2 lžíce oleje, cibule' });
  note.value = draft?.note ?? '';

  // The text is not lost with the page.
  let keeping = Promise.resolve();
  let timer = 0;
  let isSent = false;
  const keep = () => {
    clearTimeout(timer);
    keeping = keeping.then(async () => {
      if (isSent || note.value === (draft?.note ?? '')) return;
      if (note.value.trim()) draft = await keepDraft({ kind: 'recipe', note: note.value }, draft);
      else if (draft) {
        await dropDraft(draft);
        draft = null;
      }
    });
    return keeping;
  };
  const error = h('p', { class: 'error', role: 'alert' });
  note.addEventListener('input', () => {
    error.textContent = tooLong(note.value.trim(), LONGEST) ?? '';
    clearTimeout(timer);
    timer = setTimeout(keep, PAUSE_MS);
  });
  onLeaving(keep, signal);
  signal.addEventListener('abort', keep);

  const read = async (file = null) => {
    const text = note.value.trim();
    if (!file && !text) {
      note.focus();
      throw new api.ApiError('Napiš, co v tom je, nebo recept vyfoť.', 422);
    }
    // It stands under the text already.
    if (tooLong(text, LONGEST)) {
      note.focus();
      return;
    }
    await keep();
    const { key, safe } = await readRecipe({ note: text, file }, draft);
    isSent = true;
    if (!safe) notice(NO_ROOM);
    location.replace(`#/recept/${key}`);
  };
  /** The picker may never answer, so nothing waits for it. */
  const photograph = (camera) => () => {
    pickPhoto({ camera }).then(read).catch((problem) => {
      if (!(problem instanceof api.ApiError)) throw problem;
      error.textContent = problem.message;
    });
  };
  if (!analyses.available) return h('section', { class: 'plain-page' }, h('h1', {}, 'Nový recept'),
    h('p', {}, analyses.isOff ? 'Rozbory přes AI má tvůj účet vypnuté, zapnout je může správce.' : 'Čtení receptů není na serveru zapnuté.'),
    h('p', {}, 'Recept vznikne i\u00a0z\u00a0jídla zapsaného ručně: otevři ho a\u00a0zvol Mezi moje jídla.'),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/znovu' }, 'Zpět')));
  const write = form({ button: 'Přečíst', busy: 'Ukládám…', back: h('a', { class: 'button', href: '#/znovu' }, 'Zpět'), onsubmit: () => read() },
    field('Napiš nebo vlož recept', note, 'Suroviny s\u00a0množstvím stačí, postup vadit nebude.'),
    error,
    h('p', { class: 'or' }, 'nebo'),
    h('div', { class: 'actions' },
      h('button', { type: 'button', onclick: photograph(true) }, icon('camera'), 'Vyfotit recept'),
      h('button', { type: 'button', onclick: photograph(false) }, icon('gallery'), 'Galerie')));
  write.classList.add('editor');
  return h('section', { class: 'plain-page' }, h('h1', {}, 'Nový recept'),
    h('p', { class: 'hint' }, 'Navaříš jednou a\u00a0pak už jen klepneš, kolik porcí to bylo.'), write);
}

/** What was read, or how far it is. */
export async function readingRecipe({ key, session, signal, restart }) {
  await ready();
  const job = () => recipeOf(key);
  if (!job()) {
    location.replace('#/znovu');
    return h('div', {});
  }
  const remove = async () => {
    if (!await confirmed('Zahodit recept?', 'Zmizí i\u00a0to, co je v\u00a0něm opravené.', 'Zahodit', 'Nechat')) return;
    await throwRecipe(key);
    location.replace('#/znovu');
  };
  const again = repeating(async (request) => {
    await readAgain(key, request);
    scrollTo({ top: 0, behavior: 'instant' });
    await restart();
  }, { hint: 'Nové čtení nahradí i\u00a0to, co je tu opravené.', sameHint: 'Přečte to znovu stejný model a\u00a0nahradí i\u00a0to, co je tu opravené.', isSame: () => Boolean(session().analyses.sameAgain?.includes('recipe')), label: 'Text receptu nebo poznámka', longest: LONGEST });
  const end = [again.element, h('p', { class: 'entry-remove' }, h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Zahodit recept'))];
  if (recipeState(job()).state === 'read') return checkRecipe({ job, end, again, signal });

  const body = h('div', { class: 'plain-page-part', role: 'status' });
  const draw = () => {
    if (!job()) return;
    const { state, message, slow } = recipeState(job());
    // The screen of what was read is another one.
    if (state === 'read') {
      restart();
      return;
    }
    fill(body,
      status(MARKS[state], state === 'failed' ? message ?? SAID.failed : slow ? 'Odesílá se dlouho, asi je slabý signál' : SAID[state]),
      state !== 'failed' && h('p', { class: 'hint' }, 'Bývá to do deseti vteřin. Můžeš to zavřít, recept najdeš na dnešku.'),
      (state === 'waiting' || slow || job().state === 'refused') && h('button', { type: 'button', onclick: () => tryAgain(key) }, 'Zkusit teď'));
    again.update(state === 'failed' && job().answer ? job().answer.analysis : null);
  };
  const load = refreshing(async () => {
    let isReading;
    try {
      isReading = await followRecipes();
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      return 'offline';
    }
    if (!signal.aborted) draw();
    return isReading ? 'waiting' : 'settled';
  }, signal);
  queue.addEventListener('change', () => { if (!signal.aborted) draw(); }, { signal });
  queue.addEventListener('sent', load, { signal });
  draw();
  load();
  return h('section', { class: 'plain-page' }, h('h1', {}, recipeName(job())), body, end,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na dnešek')));
}

async function checkRecipe({ job, end, again, signal }) {
  await prepare();
  const { key, answer, typed } = job();
  const { message } = recipeState(job());
  const better = (position) => answer.proposals.find((one) => one.position === position);
  const food = typed ?? { ...answer, items: answer.items.map((item, position) => ({ ...item, better: better(position) })) };
  again.update(answer.analysis);
  const screen = editor({
    heading: 'Sedí recept?',
    food,
    pot: { ...food, isRead: !typed },
    intro: [
      message && status('missing', `Nové čtení se nepovedlo, tohle je to předchozí. ${message}`),
      answer.confidence === 'low' && h('p', { class: 'hint' }, 'Tenhle odhad je hodně nejistý, projdi hlavně množství.'),
    ],
    end,
    back: '#/',
    // All of it stays in the phone, so nobody has to be asked.
    guard: () => {},
    save: async (content) => {
      await written.stop();
      const { id } = await saveRecipe(key, content);
      return `#/moje/${id}/kolik/novy`;
    },
  });
  const written = keepWritten(screen, screen.content, (content) => (job() ? keepChanges(key, content) : null), signal);
  return screen.element;
}
