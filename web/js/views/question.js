// "Můžu tohle?": one question and its answer, a dish or a whole menu.

import { tellRefused } from '../allowed.js';
import * as api from '../api.js';
import * as diary from '../diary.js';
import { announce, confirmed as asks, fill, h, icon, notice } from '../dom.js';
import { brief, gramsLeft, kcal, momentOf, named, now, said as saidMoment, tied } from '../format.js';
import { energyEffect, watched } from '../energy.js';
import { holds, isStuck, isUncountedAt, noJudgement, uncountedWords, watchHolding, withUncounted } from '../holding.js';
import { askPortion, balance, contents, impact, mostFat, questionTitle, status, thumbnail, unansweredWords } from '../parts.js';
import { isSame, portionName, scaled } from '../portion.js';
import * as questions from '../questions.js';
import { discard, MEAL_JOBS, queue, ready, send, takeBack, tryAgain, unmake, unsent } from '../queue.js';
import { withFood, withJobs } from '../reckoning.js';
import { refreshing } from '../refresh.js';
import { repeating } from '../repeating.js';
import { seen } from '../seen.js';
import { standing } from '../standing.js';
import { steady, untouched } from '../touch.js';
import { unsentThumbnail } from '../unsent.js';
import { backToForm, mendAddress } from '../mending.js';
import { advice, byItself, eatenAdvice, fitting, leftNow, mealSoFar, nothingLeft, reasonOf, saidAdvice, shortAdvice, shortVerdict } from '../verdict.js';
import { uncounted } from './uncounted.js';

/** After this long the answer is reminded to be an old one. */
const OLD_MS = 2 * 3_600_000;
/** A quick answer needs no word about the waiting. */
const PATIENCE_MS = 1000;
/** For how long the menu keeps its shape while a dish is being written. */
const KEPT_MS = 10_000;

const CHANGED = 'Dotaz se mezitím změnil. Tady je, jak vypadá teď.';

/** `name` is the number of the question, or its key until the server gives it one. */
export async function question({ name, session, signal }) {
  const { analyses } = session();
  let id = /^\d+$/.test(name) ? Number(name) : questions.idOf(name);
  const job = () => unsent('question').find(({ key }) => key === name);
  if (id === null) await ready();
  if (id === null && !job()) throw new api.ApiError('Tenhle dotaz už neexistuje.', 404);
  /** The address outlives the key, which only this phone knows. Who is just leaving has another one already, and that stays. */
  const settleAddress = () => { if (location.hash === `#/dotaz/${name}`) history.replaceState(null, '', `#/dotaz/${id}`); };
  if (id !== null && String(id) !== name) settleAddress();
  let shown = id === null ? null : questions.known(id) ?? await questions.load(id);
  /** What a tap is about: a finger holds the drawing, never what is known. */
  const drawn = seen(() => shown, CHANGED);
  const foodOf = (dish) => dish && [dish.title, dish.items];
  /** For a tap about all the dishes, or about the one at `position`; as `tapped` of `seen`. */
  const tapped = (position = null) => drawn.tapped((one, other) => {
    const [before, now] = [one, other].map((asked) => JSON.stringify((asked?.dishes ?? []).filter((dish) => position === null || dish.position === position).map(foodOf)));
    return before === now;
  });
  let offline = false;
  const told = standing();
  let late = false;
  /** Entries of other days made of the dishes, by their numbers. */
  const elsewhere = new Map();
  /** Positions of the dishes with an open detail. */
  const open = new Set();
  /** Positions of the dishes written while this screen is shown: these can be taken back without a question. */
  const recent = new Set();
  /** The order of the first look, so that dishes do not jump under the finger. */
  let order = { shape: null, positions: [] };

  const top = h('header', { class: 'answer-top' });
  const answer = h('div', { class: 'answer-body' });
  const again = repeating(async (request) => {
    tapped();
    await questions.again(id, { revision: shown.revision, ...request }).catch(async (problem) => {
      if (!(problem instanceof api.Conflict)) throw problem;
      await refresh();
      throw new api.ApiError(CHANGED, problem.status);
    });
    changed();
    scrollTo({ top: 0, behavior: 'instant' });
  }, { title: 'Nesedí to, nebo chceš něco dodat?', isThorough: () => Boolean(session().analyses.thorough?.dishes) });
  const end = h('p', { class: 'entry-remove' });
  const bar = h('nav', { class: 'bar answer-bar', 'aria-label': 'Co dál' });
  const element = h('article', { class: 'answer' }, top, answer, again.element, end, bar);

  // What this phone is just doing with a dish.
  const about = (dish) => ({ kind, question: asked, dish: one }) => kind === 'dish' && asked.id === id && one.position === dish.position;
  const eating = (dish) => unsent('dish').find(about(dish));
  const returning = (dish) => unsent('takeback').find(({ what }) => about(dish)(what));
  const isEaten = (dish) => dish.entry_id !== null && !returning(dish);

  /**
   * Is what the answer says about the present day still true? One that is only
   * remembered may be older than the last meal. That `dish` itself is being
   * written changes nothing in what was said about it.
   */
  const isConfirmed = (dish = null) => holds(questions.readAt(id), session().today, dish && eating(dish)?.key);
  const isJudged = (dish) => isEaten(dish) || isConfirmed(dish);

  /**
   * What the server says when nothing is left for any dish of a menu, else
   * null. A dish that is just being written changes nothing in it.
   */
  let spent = null;
  let brokenAt = null;
  const lookWhatIsLeft = () => {
    if (isConfirmed()) {
      brokenAt = null;
      spent = shown.dishes.length > 1 ? shown.nothing_left ?? null : null;
      return;
    }
    brokenAt ??= Date.now();
    if (offline || Date.now() - brokenAt > KEPT_MS) spent = null;
  };

  /** Today with all that waits in this phone, also for the person, null when it is not known for sure. */
  const present = (dish) => {
    const day = diary.knownDay(session().today);
    return isConfirmed(dish) && day ? withUncounted(withJobs(day, unsent(...MEAL_JOBS, 'takeback')).day, day.date, dish && eating(dish)?.key) : null;
  };
  const entryOf = ({ entry_id: entry }) => diary.knownDay(session().today)?.entries.find((one) => one.id === entry) ?? elsewhere.get(entry);

  /** The dish as it was written, also when that is only on its way; else null. */
  const written = (dish) => {
    const waiting = eating(dish);
    if (waiting) {
      const items = scaled(dish.items, waiting.factor);
      const [totals] = scaled([dish.totals], waiting.factor);
      return { ...dish, items, totals, portion: waiting.factor, date: waiting.moment.date };
    }
    if (!isEaten(dish)) return null;
    const entry = entryOf(dish);
    return { ...dish, ...dish.written, ...(entry && { items: entry.items, date: entry.date }) };
  };

  /** The verdict that says how much of the dish fits, null when nobody knows: also when something of the day is not counted. */
  const judgedRoom = (dish) => (isConfirmed() && !isPartial(dish) ? dish.verdict : null);

  /** The dish as it is known now. */
  const dishNow = ({ position }) => shown.dishes.find((one) => one.position === position);
  const eat = async (drawnDish) => {
    const check = tapped(drawnDish.position);
    const dish = dishNow(drawnDish);
    const room = judgedRoom(dish);
    const factor = await askPortion('Kolik si dáš?', { about: [h('strong', {}, tied(dish.title)), !spent && room && fitting(room)], fits: room?.portion });
    if (factor === null) return;
    check();
    if (isEaten(dishNow(dish)) || eating(dish)) return;
    recent.add(dish.position);
    const { position, title, flags, items, totals, verdict } = dish;
    const { safe } = await send({
      kind: 'dish', factor, moment: now(), question: { id, revision: shown.revision }, dish: { position, title, flags, items, totals, verdict },
    });
    if (!safe) notice('Telefon nemá místo na uložení. Nech aplikaci otevřenou, než se jídlo zapíše.');
  };

  const undo = async (drawnDish) => {
    const check = tapped(drawnDish.position);
    // It may have been written while the button was being tapped.
    const dish = dishNow(drawnDish);
    const waiting = eating(dish);
    if (waiting) {
      await discard(waiting.key);
      return;
    }
    if (!recent.has(dish.position)
      && !await asks('Smazat z jídelníčku?', `Jídlo ${named(dish.title)} zmizí ze zapsaných. Dotaz zůstane.`, 'Smazat', 'Nechat')) return;
    check();
    if (!isEaten(dishNow(dish))) return;
    await takeBack({ id: dish.entry_id }, { kind: 'dish', question: { id }, dish: { position: dish.position, title: dish.title, verdict: dish.whole ?? null } });
  };

  /**
   * Why there is no verdict, null when there is one: it does not hold any more,
   * or the dish waits to be written in another portion than it is about. Only
   * the server can say what it means for that one.
   */
  const unjudged = (dish) => {
    if (!dish.verdict) return null;
    const waiting = eating(dish);
    if (!waiting || isSame(waiting.factor, 1)) return isJudged(dish) ? null : noJudgement({ at: questions.readAt(id), date: session().today, offline });
    return waiting.problem || waiting.slow || !navigator.onLine ? 'Verdikt pro tuhle porci přijde se signálem.' : 'Verdikt pro tuhle porci se zjišťuje.';
  };

  /** The day that the verdict of the dish is about. */
  const dayOf = (dish) => written(dish)?.date ?? session().today;
  /** Is something eaten that day not in what is said about the dish? That it was refused itself is said at it. */
  const isPartial = (dish) => uncountedWords(dayOf(dish), eating(dish)?.key) !== null;

  /** What this phone or the server has done with the dish. */
  const outcome = (mark, text, more, ...buttons) => h('div', { class: 'written' },
    h('p', { role: 'status' }, icon(mark), h('span', {}, h('strong', {}, text), more && h('span', { class: 'written-more' }, more))),
    h('span', { class: 'written-actions' }, buttons));
  const retry = ({ key, kind, state, slow, problem }) => (state === 'refused' && kind !== 'takeback'
    ? h('a', { class: 'button link', href: mendAddress({ key }) }, 'Upravit')
    : (state === 'refused' || slow || problem) && h('button', { type: 'button', class: 'link', onclick: () => tryAgain(key) }, 'Zkusit znovu'));

  /** The button that writes the dish down, or what became of it. */
  const choice = (dish, isMain = true) => {
    const waiting = eating(dish);
    const back = returning(dish);
    const undoing = h('button', { type: 'button', class: 'link', 'data-focus': `undo-${dish.position}`, onclick: () => undo(dish) },
      waiting || recent.has(dish.position) ? 'Vrátit' : 'Smazat');
    if (waiting) {
      const { state, problem, slow, factor } = waiting;
      const text = state === 'refused' ? problem : problem || slow ? 'Zapíše se, až bude signál' : 'Zapisuje se';
      return outcome(state === 'refused' ? 'avoid' : 'sending', text, `, ${portionName(factor)}`, retry(waiting), undoing);
    }
    if (back) {
      const { state, problem, slow, entry } = back;
      if (state === 'refused') return outcome('avoid', problem, null, retry(back));
      if (!problem && !slow) return outcome('sending', 'Vrací se', null);
      return outcome('sending', 'Vrátí se, až bude signál', !entry && ', jestli to server už má, se zatím neví', retry(back));
    }
    if (isEaten(dish)) {
      const entry = entryOf(dish);
      return outcome('ok', 'Zapsáno', `${entry ? ` ${saidMoment(entry, session().today)}` : ''}, ${portionName(dish.written.portion)}`,
        entry && h('a', { class: 'button link', href: `#/zaznam/${entry.date}/${entry.id}` }, 'Upravit'), undoing);
    }
    if (questions.isWaiting(shown)) return null;
    return h('button', { type: 'button', class: isMain && 'primary', 'data-focus': `eat-${dish.position}`, onclick: () => eat(dish) }, 'Dám si tohle');
  };

  /** The same for the energy, null when nobody watches it. */
  const energyOf = (dish) => {
    const done = written(dish);
    const day = present(dish);
    if (!day || (done?.date && done.date !== day.date)) return null;
    const energy = watched(done ? day : withFood(day, dish));
    return energy && energyEffect((done ?? dish).totals, energy, { eaten: Boolean(done) });
  };

  /** What the dish would do to the day; one that is written has done it. */
  const effect = (dish) => {
    const done = written(dish);
    const { totals } = done ?? dish;
    const day = present(dish);
    const { limits } = shown.diet;
    const fat = h('strong', {}, `${mostFat(totals, limits.meal)} tuku`);
    const part = !done && !spent && judgedRoom(dish) && fitting(judgedRoom(dish));
    if (!day?.diet) {
      return [
        impact({ limits, eaten: limits.day, left: 0 }, 0, fat, offline ? 'Kolik dnes zbývá, teď zjistit nejde.' : 'Kolik dnes zbývá, se zjišťuje.'),
        part && h('p', { class: 'fitting' }, part),
      ];
    }
    if (done?.date && done.date !== day.date) {
      const left = dish.after?.fat;
      const bound = left >= 1 && uncountedWords(done.date, eating(dish)?.key)?.isMeal ? 'nejvýš ' : '';
      return h('div', { class: 'impact' }, h('p', {}, fat, left != null && (left > 0 ? `ten den pak zbývalo ${bound}${gramsLeft(left)}.` : 'ten den pak už nezbývalo nic.')));
    }
    const { diet } = done ? day : withFood(day, dish);
    const { over, text, bound } = balance(diet);
    const rest = done
      ? (over ? `dnes jsi ${bound}${text} přes limit` : `dnes zbývá ${bound}${text}`)
      : (over ? `pak budeš dnes ${bound}${text} přes limit` : `pak dnes zbude ${bound}${text}`);
    return [
      impact(diet, totals.fat_high, fat, `${rest}.`),
      energyOf(dish),
      part && h('p', { class: 'fitting' }, part),
    ];
  };

  const tip = (dish) => !written(dish) && dish.tip && h('p', { class: 'tip' }, h('strong', {}, 'Lehčí varianta: '), tied(dish.tip));
  const consists = (dish) => contents(written(dish) ?? dish, shown.diet?.limits, 'Hodnoty jsou odhad.');
  const energy = ({ totals }) => h('p', { class: 'answer-energy' }, h('strong', {}, kcal(totals.kcal)), ` ${mostFat(totals)} tuku`);
  const before = (dish = null) => {
    const text = shown.diet && isConfirmed() && (dish && written(dish) ? mealSoFar(dish.verdict, isUncountedAt(dayOf(dish), dish.verdict.meal_so_far?.meal, { own: eating(dish)?.key, id: dish.entry_id })) : leftNow(shown.diet, uncountedWords(session().today)?.isMeal));
    return text && h('p', { class: 'fitting' }, text);
  };

  const single = (dish) => {
    const done = written(dish);
    return [
      !dish.verdict ? energy(done ?? dish) : unjudged(dish) ? h('div', { class: 'advice' }, status('waiting', unjudged(dish))) : isEaten(dish) ? eatenAdvice(dish, shown.diet.limits, isPartial(dish)) : advice(dish, isPartial(dish)),
      dish.typical && !done && h('p', { class: 'hint' }, 'Obvyklé hodnoty takového jídla, tahle porce může být jiná.'),
      before(dish),
      dish.verdict ? effect(dish) : energyOf(dish),
      tip(dish),
      consists(dish),
    ];
  };

  /** The one dish to have when nothing is left. */
  const lightest = (dish) => {
    const done = written(dish);
    const { totals } = done ?? dish;
    return h('section', { class: 'lightest' },
      h('p', { class: 'hint' }, 'Nejlehčí z nabídky'),
      h('h2', {}, tied(dish.title)),
      h('p', {}, h('strong', {}, `${mostFat(totals, shown.diet.limits.meal)} tuku`), `, ${kcal(totals.kcal)}`),
      byItself(dish),
      tip(dish),
      choice(dish));
  };

  /** One line under the name: what speaks for the dish or against it. */
  const said = (dish) => {
    const { totals, verdict } = dish;
    if (!verdict) return h('span', { class: 'dish-fat' }, `${mostFat((written(dish) ?? dish).totals)} tuku`);
    if (spent && !written(dish)) return byItself(dish);
    // Why there is no verdict is said once for all of them.
    if (unjudged(dish)) return h('span', { class: 'dish-fat' }, eating(dish) ? unjudged(dish) : kcal(totals.kcal));
    return isEaten(dish) ? shortVerdict(dish, isPartial(dish)) : shortAdvice(dish, isPartial(dish));
  };

  const row = (dish) => {
    const { position, verdict } = dish;
    const done = written(dish);
    const { totals } = done ?? dish;
    const detail = h('div', { class: 'dish-detail', id: `dish-${position}`, hidden: !open.has(position) },
      verdict && [!spent && !unjudged(dish) && reasonOf(verdict) && h('p', {}, reasonOf(verdict)), effect(dish)],
      !verdict && energyOf(dish),
      tip(dish),
      choice(dish, !spent),
      consists(dish));
    const button = h('button', {
      type: 'button', class: 'dish-row', 'aria-expanded': String(open.has(position)), 'aria-controls': `dish-${position}`, 'data-focus': `dish-${position}`,
      onclick: () => {
        const opened = !open.delete(position);
        if (opened) open.add(position);
        detail.hidden = !opened;
        button.setAttribute('aria-expanded', String(opened));
      },
    },
    h('span', { class: 'dish-text' },
      h('strong', { class: 'dish-title' }, tied(dish.title)),
      said(dish),
      done && h('span', { class: 'dish-written' }, isEaten(dish) ? 'Zapsáno' : 'Zapisuje se')),
    h('span', { class: 'dish-side' },
      h('strong', {}, verdict ? mostFat(totals, shown.diet.limits.meal) : kcal(totals.kcal), verdict && h('span', { class: 'visually-hidden' }, ' tuku'))),
    icon('open'));
    return h('li', {}, button, detail);
  };

  const drawTop = () => {
    const waiting = job();
    const at = momentOf(shown ? questions.askedAt(shown) : waiting.created);
    const many = shown?.dishes.length > 1;
    const day = many && present();
    const left = day?.diet && balance(day.diet);
    fill(top,
      waiting ? unsentThumbnail(waiting) : thumbnail(shown),
      h('div', {},
        h('h1', {}, shown ? questionTitle(shown) : brief(waiting.note) || 'Dotaz z fotky'),
        spent && h('p', {}, `${nothingLeft(spent, shown.diet)}${spent.lightest === null ? '' : ' Když už něco, tak to nejlehčí.'}`),
        !spent && h('p', {}, `${many && shown.diet && isConfirmed() ? 'Od nejvhodnějšího. ' : ''}Dotaz ${saidMoment(at, session().today)}`),
        !spent && left && h('p', {}, left.over ? `Dnes jsi ${left.bound}${left.text} tuku přes limit` : `Dnes zbývá ${left.bound}${left.text} tuku`)));
  };

  /** Whether the answer still holds. Of a single dish without a verdict it is said in the place of the verdict. */
  const tell = (isSingle) => {
    const isSure = isConfirmed();
    if (offline) told.say(isSure || isSingle ? 'Bez signálu. Tohle je poslední známý stav.' : 'Bez signálu. Tohle je starší odpověď, od té doby se den mohl změnit.');
    else told.say(!isSure && late && !isSingle && (isStuck(session().today) ? noJudgement({ date: session().today, offline }) : 'Ověřuje se, jestli odpověď ještě platí.'), 'waiting');
  };
  /** What the person should know before believing the answer. */
  const remarks = () => {
    const { analysis, dishes } = shown;
    const known = dishes.length > 0;
    const confirmed = isConfirmed();
    return [
      questions.isWaiting(shown) && status('waiting', known ? 'Zjišťuje se znovu, zatím platí původní odpověď.' : 'Zjišťuje se. Můžeš to zavřít, odpověď najdeš na dnešku.'),
      analysis.state === 'failed' && status('missing', `${known ? 'Nový rozbor se nepovedl, platí původní odpověď.' : 'Bez odpovědi.'} ${unansweredWords(shown, session().analyses.isOff)}`),
      known && shown.diet && (dishes.length === 1 ? uncounted(dayOf(dishes[0]), eating(dishes[0])?.key) : uncounted(session().today)),
      known && shown.diet && confirmed && !offline && Date.now() - questions.askedAt(shown) > OLD_MS
        && status('waiting', 'Zbývající tuk se počítá k tomuhle okamžiku, ne k době dotazu.'),
    ];
  };

  /** Not sent yet: nothing is known but why. */
  const drawUnsent = ({ key, state, problem, slow }) => {
    fill(answer,
      status(state === 'refused' ? 'avoid' : 'sending', state !== 'sending' ? (problem ?? 'Čeká na odeslání') : slow ? 'Odesílá se dlouho, asi je slabý signál' : 'Odesílá se'),
      state !== 'refused' && h('p', { class: 'hint' }, 'Můžeš to zavřít, odpověď najdeš na dnešku.'),
      h('div', { class: 'actions' },
        state === 'refused' && analyses.available ? h('button', { type: 'button', onclick: () => putRight(key) }, 'Upravit')
          : (state !== 'sending' || slow) && h('button', { type: 'button', onclick: () => tryAgain(key) }, state === 'waiting' ? 'Odeslat teď' : 'Zkusit znovu'),
        h('button', { type: 'button', class: 'danger', onclick: () => forget(key) }, 'Smazat')));
    fill(bar, back());
  };

  /** The form opens on the day. */
  const putRight = async (key) => {
    await backToForm(key);
    location.replace('#/');
  };

  const forget = async (key) => {
    // It may have got to the server while the button was being tapped, or while the person is asked.
    if (id !== null) {
      await remove();
      return;
    }
    if (!await asks('Smazat dotaz?', job()?.tried ? 'Možná už na server dorazil, pak se smaže i tam.' : 'Ještě není na serveru, takže se nedá vrátit.', 'Smazat', 'Nechat')) return;
    if (id !== null) {
      await removeSent();
      return;
    }
    await unmake(key, { kind: 'question' });
    location.replace('#/');
  };

  const removeSent = async () => {
    await questions.remove(id);
    location.replace('#/');
    notice('Dotaz je smazaný.');
  };
  const remove = async () => {
    if (await asks('Smazat dotaz?', `Zmizí${shown?.analysis.photo ? ' i s fotkou' : ''}. Co je zapsané v jídelníčku, zůstane.`, 'Smazat', 'Nechat')) await removeSent();
  };

  const back = (short = false) => h('a', { class: 'button', href: '#/' }, h('span', {}, 'Zpět', !short && h('span', { class: 'bar-more' }, ' na dnešek')));

  /** The whole answer about more dishes. */
  const menu = (list) => {
    const first = spent && list.find(({ position }) => position === spent.lightest);
    const others = list.filter((dish) => dish !== first);
    return [
      first && lightest(first),
      spent && !first && h('p', { class: 'fitting' }, 'Nic lehkého tu není. I to nejlehčí je samo přes limit na jedno jídlo.'),
      !spent && before(),
      list.some(({ typical }) => typical) && h('p', { class: 'hint' }, spent ? 'Hodnoty jsou obvyklé, skutečná porce může být jiná.' : 'Obvyklé hodnoty takových jídel, skutečná porce může být jiná.'),
      spent && h('h2', {}, first ? 'Ostatní, od nejlehčího' : 'Od nejlehčího'),
      h('ul', { class: 'dishes' }, others.map(row)),
    ];
  };

  /** In the order of the first look, as long as the dishes are the same ones. */
  const dishes = () => {
    const shape = `${shown.revision} ${spent !== null}`;
    if (order.shape !== shape) {
      order = { shape, positions: shown.dishes.map(({ position }) => position) };
    }
    return order.positions.map((position) => shown.dishes.find((dish) => dish.position === position)).filter(Boolean);
  };

  let shape = '';
  const draw = steady(() => {
    drawn.draw();
    if (shown) tellRefused('question', shown);
    const waiting = job();
    if (!waiting && !shown) return;
    if (shown) lookWhatIsLeft();
    const states = unsent('question', ...MEAL_JOBS, 'takeback').map(({ key, kind, state, problem, slow }) => [key, kind, state, problem, slow]);
    const look = JSON.stringify([shown, offline, isConfirmed(), uncountedWords(session().today), spent, shown?.dishes.map((dish) => [unjudged(dish), isPartial(dish)]), late, states, diary.knownDay(session().today), [...elsewhere], [...recent]]);
    if (look === shape) return;
    shape = look;
    drawTop();
    if (waiting) {
      drawUnsent(waiting);
      return;
    }
    const list = dishes();
    tell(list.length === 1);
    const [only] = list.length === 1 ? list : [];
    fill(answer, remarks(),
      only && single(only),
      list.length > 1 && menu(list));
    const repeatable = analyses.available && !questions.isWaiting(shown) && shown.analysis.photo?.large !== false
      && !shown.dishes.some((dish) => dish.entry_id !== null || eating(dish) || returning(dish));
    again.update(repeatable ? shown.analysis : null);
    fill(end,
      h('a', { class: 'button link', href: '#/dotazy' }, 'Minulé dotazy'),
      h('button', { type: 'button', class: 'link danger', onclick: remove }, 'Smazat dotaz'));
    const next = only && choice(only);
    fill(bar, told.element, back(next && !next.matches('.written')), next);
    if (!questions.isWaiting(shown)) questions.see(id);
  }, signal);

  const refresh = refreshing(async () => {
    if (id === null) return 'settled';
    const { today } = session();
    try {
      const before = shown && questions.isWaiting(shown);
      await Promise.all([questions.load(id), diary.loadDay(today, today)]);
      const fresh = questions.known(id);
      for (const dish of fresh.dishes) {
        if (dish.entry_id === null || entryOf(dish)) continue;
        await api.entry(dish.entry_id).then((entry) => elsewhere.set(entry.id, entry), (problem) => { if (problem.status !== 404) throw problem; });
      }
      shown = fresh;
      offline = false;
      if (before && !questions.isWaiting(fresh) && !signal.aborted) tellAnswer();
    } catch (problem) {
      if (signal.aborted) return 'settled';
      if (problem.status === 404) {
        location.replace('#/dotazy');
        notice('Tenhle dotaz už neexistuje.');
        return 'settled';
      }
      if (!(problem instanceof api.ApiError) || !problem.passing) throw problem;
      offline = true;
    }
    await untouched();
    if (signal.aborted) return 'settled';
    draw();
    if (offline) return 'offline';
    return questions.isWaiting(shown) ? 'waiting' : 'settled';
  }, signal);

  const tellAnswer = () => {
    const { dishes: [first] } = shown;
    if (!first) announce(`Bez odpovědi. ${unansweredWords(shown, session().analyses.isOff)}`);
    else announce(shown.dishes.length === 1 && first.verdict && isJudged(first) ? `${first.title}: ${saidAdvice(first, isPartial(first))}` : questionTitle(shown));
  };

  /** Shows what the server has just confirmed, then asks it for the rest. */
  const changed = () => {
    shown = questions.known(id) ?? shown;
    draw();
    refresh();
  };

  watchHolding(() => isConfirmed(), { draw, ask: refresh }, signal);
  queue.addEventListener('sent', ({ detail: { job: sent, result } }) => {
    if (sent.kind === 'question' && sent.key === name) {
      id = result.id;
      settleAddress();
      changed();
    } else if (sent.kind === 'dish' && sent.question.id === id) {
      // Written by another phone before, so it is not to be taken back by one tap here.
      if (!isSame(result.portion, sent.factor)) recent.delete(sent.dish.position);
      changed();
    }
  }, { signal });
  queue.addEventListener('gone', ({ detail: { job: { what } } }) => {
    if (what.kind !== 'dish' || what.question.id !== id) return;
    recent.delete(what.dish.position);
    changed();
  }, { signal });
  const patience = setTimeout(() => {
    late = true;
    draw();
  }, PATIENCE_MS);
  signal.addEventListener('abort', () => clearTimeout(patience));

  draw();
  refresh();
  return element;
}
