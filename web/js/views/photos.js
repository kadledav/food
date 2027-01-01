// More photos at once: when each was taken and which of them are one meal. One
// button writes them all.

import { dayAddress } from '../address.js';
import * as api from '../api.js';
import {
  addPhotos, batch, canJoin, change, countWritten, divide, dropAll, interrupted, isKnown, isPreparing, meals, MOST_OF_MEAL, progress, sendAll,
} from '../batch.js';
import { pickPhotos } from '../capture.js';
import { confirmed, fill, h, notice } from '../dom.js';
import { clock, listed, mealName, now, onDay, plural, said } from '../format.js';
import { status } from '../parts.js';
import { onItsWay } from '../queue.js';
import { telling } from '../refresh.js';
import { steady, untouched } from '../touch.js';
import { changeWhen } from '../when.js';

const photosOf = (count) => plural(count, 'fotka', 'fotky', 'fotek');
const mealsOf = (count) => plural(count, 'jídlo', 'jídla', 'jídel');

/** {limit, left} of the analyses of today; null when the server does not say now. */
async function readAllowance() {
  try {
    const { analyses } = await api.session();
    if (!analyses) return null;
    // What waits in this phone takes its share first.
    const waiting = onItsWay('meal', 'question', 'table', 'recipe').length;
    return { limit: analyses.limit, left: Math.max(0, analyses.limit - analyses.spent - waiting) };
  } catch (problem) {
    if (!(problem instanceof api.ApiError)) throw problem;
    return null;
  }
}

/** With more of them left nobody has to count. */
const FEW_LEFT = 20;

/** Said before anything is sent: how many of the meals the model will still look at today. */
function allowanceWords(allowance, count, daily) {
  if ((allowance?.limit ?? daily) === 0) return status('missing', `Rozbory přes AI má tvůj účet vypnuté, zapnout je může správce. ${count === 1 ? 'Jídlo se zapíše' : 'Jídla se zapíšou'} bez hodnot, doplníš je ručně.`);
  if (!allowance) return h('p', { class: 'hint' }, `Bez signálu se neví, kolik rozborů dnes zbývá. Na den jich je ${daily}. Fotky se odešlou samy.`);
  const { left, limit } = allowance;
  if (count <= left && left > FEW_LEFT) return null;
  if (count <= left) return h('p', { class: 'hint' }, `Rozbor vezme ${count} z\u00a0${left}, které dnes zbývají.`);
  const over = count - left;
  const isOne = over === 1;
  const which = left === 0 ? (isOne ? 'Jídlo' : 'Všechna') : isOne ? 'Poslední jídlo' : `${over < 5 ? 'Poslední' : 'Posledních'} ${mealsOf(over)}`;
  const isSingular = isOne || (left > 0 && over > 4);
  const rest = `${which} se ${isSingular ? 'zapíše' : 'zapíšou'} bez hodnot. Zítra u\u00a0${isOne ? 'něj' : 'nich'} klepni na Zkusit znovu, nebo ${isOne ? 'ho' : 'je'} teď vynech.`;
  const spent = left === 0 ? `Dnešní rozbory jsou vyčerpané (${limit} na den).`
    : `Dnes už ${left > 1 && left < 5 ? 'zbývají' : 'zbývá'} jen ${plural(left, 'rozbor', 'rozbory', 'rozborů')} a\u00a0k\u00a0zapsání ${count < 5 ? 'jsou' : 'je'} ${mealsOf(count)}.`;
  return status('missing', `${spent} ${rest}`);
}

/** `session` returns the present one, `guard` takes what asks before the screen is left. */
export async function photos({ session, guard, signal }) {
  const lead = h('div', { class: 'plain-page-part', role: 'status' });
  const list = h('div', { class: 'plain-page-part' });
  const error = h('p', { class: 'error', role: 'alert' });
  const submit = h('button', { type: 'button', class: 'primary', onclick: () => write() }, 'Zapsat vše');
  const element = h('section', { class: 'plain-page photos' },
    h('h1', {}, 'Fotky jídel'),
    lead, list, error,
    h('nav', { class: 'bar', 'aria-label': 'Co s\u00a0nimi' }, h('a', { class: 'button', href: '#/' }, 'Zahodit'), submit));

  const addresses = new Map();
  signal.addEventListener('abort', () => { for (const address of addresses.values()) URL.revokeObjectURL(address); });
  const picture = ({ key, small }, name) => {
    if (!addresses.has(key)) addresses.set(key, URL.createObjectURL(new Blob([small], { type: 'image/jpeg' })));
    return h('img', { class: 'thumbnail', src: addresses.get(key), alt: name, width: 72, height: 72 });
  };

  let shown = [];
  let allowance;
  const kept = () => shown.flatMap(({ photos: some }) => some).filter(({ out }) => !out);

  const more = async () => {
    const files = await pickPhotos({ camera: false, many: true });
    addPhotos(files, now().date);
    await load();
  };

  const drawLead = () => {
    const { count = 0, done = 0, failed = 0, extra = 0 } = progress() ?? {};
    const lost = interrupted();
    const again = (words) => h('button', { type: 'button', class: 'link', 'data-focus': 'more', onclick: more }, words);
    fill(lead,
      isPreparing() && h('p', { class: 'loading', 'aria-busy': 'true' }, `Připravuju ${done + 1}. fotku z\u00a0${count}…`),
      lost > 0 && h('div', {}, status('missing', `Příprava se přerušila, ${lost === 1 ? 'jedna vybraná fotka tu chybí' : `${photosOf(lost)} z\u00a0vybraných tu chybí`}. V\u00a0galerii ${lost === 1 ? 'zůstala' : 'zůstaly'}.`), again('Vybrat znovu')),
      failed > 0 && h('div', {}, status('missing', `${failed === 1 ? 'Jedna fotka nejde' : `${photosOf(failed)} ${failed < 5 ? 'nejdou' : 'nejde'}`} otevřít, proto tu ${failed === 1 ? 'není' : 'nejsou'}.`), again('Vybrat jinou')),
      extra > 0 && h('div', {}, status('missing', `Najednou jde ${photosOf(count)}. ${plural(extra, 'zbylou', 'zbylé', 'zbylých')} vyber potom.`)),
      kept().length > 0 && allowance !== undefined && allowanceWords(allowance, countWritten(shown) + (isPreparing() ? count - done : 0), session().analyses.limit));
  };

  /** One question for all that do not say when they were taken. Resolves to whether it was answered. */
  const ask = async ({ photos: some, moment }) => {
    let isAnswered = false;
    await changeWhen(moment, async (chosen) => {
      await change(some, { moment: chosen });
      isAnswered = true;
    });
    await read();
    return isAnswered;
  };

  /** `about` stands next to the picture, `actions` before the way out. */
  const row = (photo, about, actions = null) => h('li', { class: photo.out ? 'out' : '' },
    picture(photo, photo.taken ? `Fotka z\u00a0${clock(photo.taken.time)}` : 'Fotka bez času'),
    h('span', { class: 'photo-about' }, about, photo.out && h('span', {}, 'Nezapíše se')),
    h('span', { class: 'photo-actions' }, actions, h('button', { type: 'button', class: 'link', 'data-focus': `out-${photo.key}`, onclick: async () => { await change([photo], { out: !photo.out }); await read(); } }, photo.out ? 'Vrátit' : 'Vynechat')));

  const wayPlace = (group, each) => `${each ? 'each' : 'one'}-${group[0].key}`;
  /** Are the photos that belong together one meal, or is each another one? */
  const choice = ({ group, isEach, isTooMany }) => {
    const count = photosOf(group.filter(({ out }) => !out).length);
    const reason = isTooMany && `why-${group[0].key}`;
    const way = (name, each) => h('button', {
      type: 'button', 'aria-pressed': String(isEach === each), disabled: isTooMany && !each, 'aria-describedby': !each && reason, 'data-focus': wayPlace(group, each),
      onclick: async () => { await divide(group, each); await read(); },
    }, name);
    return h('div', { class: 'choices one-or-each', role: 'group', 'aria-label': `${count}: jedno jídlo, nebo každá zvlášť?` },
      h('p', {}, count), way('Jedno jídlo', false), way('Každá zvlášť', true),
      isTooMany && h('p', { id: reason, class: 'hint' }, `Do jednoho jídla jdou nejvýš ${MOST_OF_MEAL} fotky. Takhle se každá počítá zvlášť, ty navíc můžeš vynechat.`));
  };
  /** One meal with the one before it; its button is gone then, so the focus goes to what it has become. */
  const joinTo = async (before, one) => {
    // It joins what stands before it then: another photo may have got ready meanwhile.
    const all = await meals();
    const has = ({ photos: some }, { key }) => some.some((other) => other.key === key);
    const place = all.findIndex((other) => has(other, one.photos[0]));
    if (place < 1 || !has(all[place - 1], before.photos.at(-1))) {
      await read();
      throw new api.ApiError('Mezitím přibyla další fotka. Podívej se, k\u00a0čemu tahle patří.', 409);
    }
    await change([one.photos[0]], { joined: true });
    await read();
    list.querySelector(`[data-focus="${CSS.escape(wayPlace(before.group, false))}"]`)?.focus();
  };

  const meal = (one, index) => {
    const { photos: some, moment, group, isEach } = one;
    const left = some.filter(({ out }) => !out).length;
    const isAsking = !isKnown(moment);
    const asked = left || some.length;
    const text = said(moment, now().date);
    const before = shown[index - 1];
    const isFirst = before?.group !== group;
    const heading = h('h2', {}, isAsking ? 'Kdy to bylo?' : [mealName(moment.meal), h('small', {}, text)]);
    const when = h('button', { type: 'button', class: isAsking ? '' : 'link', 'data-focus': `when-${some[0].key}`, onclick: () => ask(one) }, isAsking ? 'Vybrat den' : 'Změnit');
    // One photo with its time needs only one row.
    const isRow = some.length === 1 && !isAsking;
    return h('section', { class: 'photo-meal' },
      isFirst && group.length > 1 && choice(one),
      !isRow && h('div', { class: 'heading' }, heading, when),
      isAsking && h('p', { class: 'hint' }, asked === 1 ? 'Fotka neříká, kdy vznikla.' : `${photosOf(asked)} ${asked < 5 ? 'neříkají' : 'neříká'}, kdy ${asked < 5 ? 'vznikly' : 'vzniklo'}.`),
      h('ul', {}, isRow ? row(some[0], heading, when) : some.map((photo) => row(photo, photo.taken && h('span', {}, clock(photo.taken.time))))),
      left > 1 && !isEach && h('p', { class: 'hint' }, 'Spočítá se najednou, stejný talíř jen jednou.'),
      before && canJoin(one, before) && h('p', {}, h('button', { type: 'button', class: 'link', 'data-focus': `join-${some[0].key}`, onclick: () => joinTo(before, one) }, 'Patří k\u00a0předchozímu jídlu')));
  };

  let drawn = '';
  const draw = steady(() => {
    if (signal.aborted) return;
    drawLead();
    // Without the pictures, which never change.
    const shape = JSON.stringify([now().date, shown.map(({ photos: some, group, ...rest }) => [rest, group[0].key, some.map(({ key, out }) => [key, out])])]);
    if (shape === drawn) return;
    drawn = shape;
    fill(list, shown.map(meal), shown.length === 0 && !isPreparing() && h('p', { class: 'empty' }, 'Žádná fotka tu nečeká.'));
  }, signal);
  let reads = 0;
  const read = async () => {
    reads += 1;
    const mine = reads;
    const found = await meals();
    // The next photo may get ready while a button is being tapped.
    await untouched();
    // An older answer must not replace a newer one.
    if (mine !== reads) return;
    shown = found;
    draw();
  };

  const done = () => {
    notice('Fotky už jsou vyřízené v\u00a0jiném okně.');
    location.replace('#/');
  };

  const write = async () => {
    error.textContent = '';
    const busy = (words) => {
      submit.textContent = words;
      submit.setAttribute('aria-busy', 'true');
    };
    const rest = () => {
      submit.textContent = 'Zapsat vše';
      submit.removeAttribute('aria-busy');
    };
    busy(isPreparing() ? 'Připravuju…' : 'Zapisuju…');
    try {
      while (isPreparing()) await new Promise((resolve) => { batch.addEventListener('change', resolve, { once: true }); });
      await read();
      if (shown.length === 0) return done();
      if (kept().length === 0) {
        error.textContent = 'Není co zapsat, všechny fotky jsou vynechané.';
        return;
      }
      // While the person is asked nothing is being written.
      rest();
      for (let asking; (asking = shown.find((one) => !isKnown(one.moment) && one.photos.some(({ out }) => !out)));) if (!await ask(asking)) return;
      busy('Zapisuju…');
      // Nothing can be changed any more.
      list.inert = true;
      const { moments, safe } = await sendAll();
      guard(null);
      if (moments.length === 0) return done();
      const days = [...new Set(moments.map(({ date }) => date))].sort().reverse();
      const count = (date) => moments.filter((one) => one.date === date).length;
      if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídla odešlou.');
      else notice(`Zapsáno: ${listed(days.map((date) => `${mealsOf(count(date))} ${onDay(date, now().date)}`))}.`);
      location.replace(dayAddress(days[0]));
    } finally {
      list.inert = false;
      rest();
    }
  };

  const load = telling(async () => {
    await read();
    allowance = await readAllowance();
    await untouched();
    draw();
    return 'settled';
  }, signal);

  guard(async () => {
    const isAny = isPreparing() || shown.length > 0;
    if (isAny && !await confirmed('Zahodit fotky?', 'Nic z\u00a0nich se nezapíše. V\u00a0galerii zůstanou.', 'Zahodit', 'Nechat')) return false;
    await dropAll();
    return true;
  });
  batch.addEventListener('change', read, { signal });
  document.addEventListener('newday', draw, { signal });
  addEventListener('online', load, { signal });
  await read();
  load();
  return element;
}
