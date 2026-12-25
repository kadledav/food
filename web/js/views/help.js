// "Nápověda": how to begin, what each button does and how it works inside. All
// of it is in the page itself, so it opens without a signal too. The words are
// in help/.

import { sentencesOf } from '../captions.js';
import { fill, h } from '../dom.js';
import { number, tied } from '../format.js';
import { ADDED } from '../help/added.js';
import { GROUPS, STEPS } from '../help/buttons.js';
import { ANSWERS, SOURCES } from '../help/inside.js';
import { onDiet } from '../person.js';
import { matches } from '../words.js';

const START = 'Začni tady';
const BUTTONS = 'Co dělá které tlačítko';
const INSIDE = 'Jak to funguje uvnitř';
const VIDEO = '/video/napoveda';

/**
 * What the help goes by. What an older server did not say counts as being there.
 * `isOff`: the server could analyse, but this account may have no analysis.
 */
const present = ({ today, user, analyses: { available, limit, isOff = available && limit === 0, thorough, costs = null }, google, product_search: products }) => ({
  today, google, products: products !== false, analyses: available && limit > 0, isOff, limit, diet: onDiet(), admin: user.role === 'admin',
  // What "Zkusit přesněji" means for a meal: 'model', 'effort', or nothing more.
  thorough: thorough?.meal ?? null, costs,
});

/** Something of the content, for those that it depends on. */
const said = (what, at) => (typeof what === 'function' ? what(at) : what);
const all = (list, at) => (list ?? []).map((one) => said(one, at)).filter(Boolean);
const forWhom = (items, at) => items.filter(({ only }) => !only || only(at));

/** A sentence with the names of buttons, which are between stars. */
const words = (text) => tied(text).split('*').map((part, index) => (index % 2 ? h('strong', {}, part) : part));
const points = (texts) => h('ul', { class: 'points' }, texts.map((text) => h('li', {}, words(text))));

const buttonBody = ({ say, to }, at) => [
  all(say, at).map((text) => h('p', {}, words(text))),
  to && h('p', {}, h('a', { class: 'button', href: said(to[0], at) }, to[1])),
];

/** What a month costs by the number of photos. */
const spending = ({ title, about, rows, say }, { limit }) => h('details', { class: 'monthly' }, h('summary', {}, title),
  h('p', {}, tied(about)),
  rows.length > 0 && h('table', {},
    h('thead', {}, h('tr', {}, h('th', { scope: 'col' }, 'Fotek denně'), h('th', { scope: 'col' }, 'Za měsíc'))),
    h('tbody', {}, rows.map(([count, price]) => h('tr', {}, h('th', { scope: 'row' }, count, count === limit && h('small', {}, 'tvůj denní limit')), h('td', {}, price))))),
  say.map((text) => h('p', {}, words(text))));

const FACTS = [['money', 'Peníze'], ['limit', 'Denní počet rozborů'], ['offline', 'Bez signálu']];
const sourceBody = (source, at) => {
  const never = said(source.never, at);
  return [
    h('p', {}, words(source.about)),
    h('p', {}, h('strong', {}, `${source.lead}:`)),
    points(all(source.does, at)),
    source.sent && h('details', {}, h('summary', {}, 'Co přesně se posílá'), points(all(source.sent, at)), never && h('p', {}, words(never))),
    h('dl', { class: 'facts' }, FACTS.filter(([key]) => key !== 'limit' || at.analyses).map(([key, name]) => h('div', {}, h('dt', {}, name), h('dd', {}, said(source[key], at))))),
    source.monthly && spending(source.monthly(at), at),
  ];
};

/** How to begin, in the order to do it. */
const stepsList = (steps) => h('ol', { class: 'steps' }, steps.map(([title, text]) => h('li', {}, h('strong', {}, title), h('p', {}, words(text)))));

/** Everything that is searched: {id, title, body, name, text}. All but `start` opens, that one is always in sight. */
function chapters(at) {
  const costsOf = ({ monthly }) => {
    if (!monthly) return [];
    const { title, about, say } = monthly(at);
    return [title, about, ...say];
  };
  const button = (item) => ({
    id: item.name ?? item.title, title: item.name ?? item.title, body: () => buttonBody(item, at),
    name: `${item.name ?? item.title} ${item.also}`, text: all(item.say, at).join(' '),
  });
  const steps = STEPS(at);
  return {
    start: { id: 'start', title: START, body: () => stepsList(steps), name: `${START} jak zacit zaciname zacatek zacatecnik prvni kroky poprve`, text: steps.flat().join(' ') },
    groups: GROUPS.map(({ id, title, items }) => ({ title, items: forWhom([...items, ...(ADDED[id] ?? [])], at).map(button) })).filter(({ items }) => items.length > 0),
    sources: forWhom(SOURCES, at).map((source) => ({
      id: source.id, title: source.title, body: () => sourceBody(source, at),
      name: `${source.title} ${source.also}`, text: [source.about, ...all(source.does, at), ...all(source.sent, at), said(source.never, at) || '', ...costsOf(source)].join(' '),
    })),
    answers: forWhom(ANSWERS, at).map(button),
  };
}

/** Those that fit what is typed, first where the name does. */
function found(items, typed) {
  const isNamed = ({ name }) => matches(name, typed);
  return [...items.filter(isNamed), ...items.filter((item) => !isNamed(item) && matches(`${item.name} ${item.text}`, typed))];
}

/** What the film says, for who does not see or play it. Its captions are the only place where the words are. */
function wordsOfFilm() {
  const box = h('div', { class: 'fold', 'aria-live': 'polite' });
  let isRead = false;
  const read = async () => {
    if (isRead) return;
    isRead = true;
    try {
      const answer = await fetch(`${VIDEO}.vtt`);
      const said = answer.ok ? sentencesOf(await answer.text()) : [];
      if (said.length === 0) throw new Error('no words');
      fill(box, h('ul', { class: 'points' }, said.map((one) => h('li', {}, tied(one)))));
    } catch {
      // The next opening tries it again.
      isRead = false;
      fill(box, h('p', {}, 'Slova k videu se nepodařilo načíst.'));
    }
  };
  return h('details', { ontoggle: ({ target }) => target.open && read() }, h('summary', {}, 'Co je ve videu, slovy'), box);
}

/** Whose photos are in the film and that they were changed, as their licence wants it. */
const photoCredit = ({ name, url, licence, licence_url: terms }) => h('p', { class: 'hint credit' }, 'Fotky jídel ve videu (oříznuté a zesvětlené): ',
  h('a', { href: url, target: '_blank', rel: 'noopener' }, name), ', ',
  h('a', { href: terms, target: '_blank', rel: 'noopener' }, licence));

/** A short film, only where the server has one. Nothing of it is loaded before somebody plays it. */
function film({ bytes, photos }, signal) {
  const about = h('p', { class: 'hint', role: 'status' });
  const player = h('video', { src: `${VIDEO}.mp4`, poster: `${VIDEO}.jpg`, preload: 'none', controls: true, playsinline: true, 'aria-label': 'Video: jak se aplikace používá' });
  const draw = () => {
    const size = `Má ${number(Math.max(1, Math.round(bytes / 1e6)))}\u00a0MB a načte se, až ho pustíš.`;
    about.textContent = !navigator.onLine ? 'Bez signálu se video nepřehraje. Všechno důležité je napsané i tady.'
      : player.error ? 'Video se nepodařilo přehrát, zkus to později. Všechno důležité je napsané i tady.' : size;
  };
  player.addEventListener('error', draw, { signal });
  player.addEventListener('loadstart', draw, { signal });
  for (const type of ['online', 'offline']) addEventListener(type, draw, { signal });
  draw();
  return h('section', { class: 'panel' }, h('h2', {}, 'Krátká ukázka'), player, about, wordsOfFilm(), photoCredit(photos));
}

export function help({ session, signal }) {
  const at = present(session());
  const { start, groups, sources, answers } = chapters(at);
  // The steps speak of what has its own item too, so they come after it.
  const everything = [...groups.flatMap(({ items }) => items), ...sources, ...answers, start];
  // The way back from a place that the help has opened leads to the same item.
  const { typed = '', opened = [] } = history.state?.help ?? {};
  const fold = ({ id, title, body }, isOpen = opened.includes(id)) => h('details', { 'data-item': id, open: isOpen }, h('summary', {}, title), h('div', { class: 'fold' }, body()));

  const search = h('input', { type: 'search', id: 'help-search', 'aria-label': 'Hledat v\u00a0nápovědě', placeholder: 'Hledat', autocomplete: 'off', enterkeyhint: 'search', value: typed });
  const count = h('p', { class: 'hint', role: 'status' });
  const results = h('div', { class: 'panel', hidden: true });

  const heading = (level, title) => h(level, { tabindex: -1 }, title);
  const buttonsHeading = heading('h2', BUTTONS);
  const insideHeading = heading('h2', INSIDE);
  /** The address stays the one of the help, so a link would not do. */
  const jump = (title, where) => h('button', { type: 'button', onclick: () => {
    where.focus({ preventScroll: true });
    where.scrollIntoView({ block: 'start' });
  } }, title);

  const whole = h('div', { class: 'help-whole' },
    h('nav', { class: 'help-parts', 'aria-label': 'Obsah' }, jump(BUTTONS, buttonsHeading), jump(INSIDE, insideHeading)),
    h('section', { class: 'panel' },
      h('h2', {}, start.title),
      start.body()),
    session().help_video && film(session().help_video, signal),
    h('section', {},
      buttonsHeading,
      h('p', { class: 'hint' }, 'Názvy jsou stejné jako na obrazovce. Klepnutím se vysvětlení otevře.'),
      groups.map(({ title, items }) => h('section', { class: 'panel' }, h('h3', {}, title), items.map((item) => fold(item))))),
    h('section', {},
      insideHeading,
      h('p', { class: 'hint' }, at.analyses ? 'Odkud se bere které číslo, co se kam posílá a co to stojí.' : 'Odkud se bere které číslo a co se kam posílá.'),
      sources.map(({ title, body }) => h('section', { class: 'panel source' }, h('h3', {}, title), body())),
      h('section', { class: 'panel' }, h('h3', {}, 'Časté otázky'), answers.map((item) => fold(item)))));

  const draw = () => {
    const text = search.value.trim();
    const isSearching = text !== '';
    const some = isSearching ? found(everything, text) : [];
    whole.hidden = isSearching;
    results.hidden = some.length === 0;
    count.textContent = !isSearching ? '' : some.length > 0 ? `Nalezeno: ${some.length}` : 'Nic takového tu není. Zkus jiné slovo.';
    count.hidden = !isSearching;
    fill(results, some.map((item, index) => fold(item, index === 0 || opened.includes(item.id))));
  };
  search.addEventListener('input', draw);
  draw();

  const element = h('section', { class: 'plain-page help-page' },
    h('h1', {}, 'Nápověda'),
    search, count, results, whole,
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/' }, 'Zpět na den')));
  element.addEventListener('click', ({ target }) => {
    if (!target.closest('a')) return;
    const open = [...element.querySelectorAll('details[data-item][open]')].map(({ dataset }) => dataset.item);
    history.replaceState({ help: { typed: search.value, opened: open } }, '');
  }, { capture: true });
  return element;
}
