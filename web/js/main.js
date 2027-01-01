// Who is logged in, which screen is shown and what happens when one fails.

import { address } from './address.js';
import * as api from './api.js';
import { forgetCopies, forgetOthers, remember, rememberFor, remembered } from './device.js';
import * as diary from './diary.js';
import { closeSheets, h, notice } from './dom.js';
import { portionName, isSame } from './portion.js';
import { named, now } from './format.js';
import { broughtBack, finish, leftScreen } from './google.js';
import * as person from './person.js';
import * as products from './products.js';
import * as questions from './questions.js';
import { queue, startSending, stopSending } from './queue.js';
import * as repertoire from './repertoire.js';
import { renewed, ROUTES } from './routes.js';
import { untouched } from './touch.js';
import { firstAccount, login } from './views/account.js';
import { accountUse } from './views/account-use.js';
import { accounts } from './views/accounts.js';
import { again } from './views/again.js';
import { day } from './views/day.js';
import { firstChoice } from './views/diet.js';
import { editEntry, editMeal, mendEntry, newEntry } from './views/editor.js';
import { entry } from './views/entry.js';
import { food, foods } from './views/foods.js';
import { goal } from './views/goal.js';
import { google } from './views/google.js';
import { help } from './views/help.js';
import { helping } from './views/helping.js';
import { history as pastQuestions } from './views/history.js';
import { overview } from './views/overview.js';
import { packageForm } from './views/package.js';
import { product } from './views/product.js';
import { photos } from './views/photos.js';
import { question } from './views/question.js';
import { reading } from './views/reading.js';
import { newRecipe, readingRecipe } from './views/recipe.js';
import { doctorReport } from './views/report.js';
import { secondStep } from './views/second-step.js';
import { settings } from './views/settings.js';
import { shortcuts } from './views/shortcuts.js';
import { spending } from './views/spending.js';
import { suggesting } from './views/suggesting.js';
import { watchVersions } from './version.js';
import { watchBar } from './viewport.js';
import { forgetWritten } from './written.js';

const PAGES = [
  [ROUTES.day, ([date], context) => day({ date, ...context })],
  [ROUTES.entry, ([date, id], context) => entry({ date, id: Number(id), ...context })],
  [ROUTES.editEntry, ([date, id], context) => editEntry({ date, id: Number(id), ...context })],
  [ROUTES.newEntry, ([date, from, name], context) => newEntry({ date, first: from ? { from, name: decodeURIComponent(name) } : null, ...context })],
  [ROUTES.fixEntry, ([key], context) => mendEntry({ key, ...context })],
  [ROUTES.again, ([date], context) => again({ date: date ?? session.today, ...context })],
  [ROUTES.search, ([date, text], context) => again({ date, wanted: decodeURIComponent(text ?? ''), ...context })],
  [ROUTES.suggestions, ([meal], context) => suggesting({ meal, ...context })],
  [ROUTES.portion, ([id, from], context) => helping({ id: Number(id), from: from ?? null, ...context })],
  [ROUTES.newRecipe, (_, context) => newRecipe(context)],
  [ROUTES.recipe, ([key], context) => readingRecipe({ key, ...context })],
  [ROUTES.meal, ([id], context) => editMeal({ id: Number(id), ...context })],
  [ROUTES.foods, () => foods()],
  [ROUTES.food, ([id], context) => food({ id: id === 'new' ? null : Number(id), ...context })],
  [ROUTES.question, ([name], context) => question({ name, ...context })],
  [ROUTES.scan, ([key], context) => product({ key, ...context })],
  [ROUTES.scanPackage, ([key], context) => packageForm({ key, ...context })],
  [ROUTES.package, ([key], context) => packageForm({ key, ...context })],
  [ROUTES.photos, (_, context) => photos(context)],
  [ROUTES.questions, (_, context) => pastQuestions(context)],
  [ROUTES.overview, ([part], context) => overview({ part, ...context })],
  [ROUTES.report, (_, context) => doctorReport(context)],
  [ROUTES.goal, (_, context) => goal(context)],
  [ROUTES.accounts, (_, context) => accounts(context)],
  [ROUTES.help, (_, context) => help(context)],
  [ROUTES.account, ([id], context) => accountUse({ id: Number(id), ...context })],
  [ROUTES.spending, (_, context) => spending(context)],
  [ROUTES.shortcuts, (_, context) => shortcuts(context)],
  [ROUTES.readingKeys, (_, context) => reading(context)],
  [ROUTES.secondStep, (_, context) => secondStep(context)],
  [ROUTES.google, (_, context) => google(context)],
  [ROUTES.settings, ([part], context) => settings({ user: session.user, leave, part, ...context })],
  [/^/, (_, context) => day({ date: session.today, ...context })],
];

/** Only lists are long and open where they were left. These always start at the top. */
const FROM_THE_TOP = new Set([
  ROUTES.entry, ROUTES.editEntry, ROUTES.newEntry, ROUTES.fixEntry, ROUTES.question, ROUTES.scan, ROUTES.scanPackage, ROUTES.package,
  ROUTES.meal, ROUTES.portion, ROUTES.newRecipe, ROUTES.recipe, ROUTES.food,
]);

const DAY_CHECK_MS = 5000;
/** How often to look whether a sheet over the day is closed. */
const SHEET_MS = 1000;

const screen = document.getElementById('screen');
/** The answer of the server about who is logged in, or the last known one. */
let session = null;
/** The login ended without anybody logging out, so the login screen says it. */
let expired = false;
/** What the way to Google has ended with, until some screen has said it. */
let told = null;
/** Asks before the shown screen is left, if it needs to; true to leave. */
let mayLeave = null;
/** Ends the work of the shown screen. */
let leaving = new AbortController();
/** Where each address was scrolled to, for the way back. */
const scrolled = new Map();
let shownAddress = null;

/** An old address becomes the present one in the same step of the history, so that the way back does not lead through it. */
function renewAddress() {
  const where = address();
  const present = renewed(where);
  if (present !== where) history.replaceState(history.state, '', `#/${present}`);
}

/** Shows what `make` returns; it gets a signal that ends with the screen. */
async function show(make, where = null) {
  leaving.abort();
  leaving = new AbortController();
  mayLeave = null;
  const { signal } = leaving;
  let content;
  try {
    content = await make(signal);
  } catch (problem) {
    if (signal.aborted) return;
    if (problem instanceof api.OtherUser) {
      await check();
      if (!signal.aborted) await route();
      return;
    }
    if (problem instanceof api.LoginNeeded) {
      await lost();
      return;
    }
    content = failed(problem);
  }
  if (signal.aborted) return;
  shownAddress = where;
  // A photo that is not written down yet stays over any screen.
  closeSheets('.capture:not([inert])');
  screen.replaceChildren(content);
  unloaded = null;
  watchBar(screen.querySelector('.bar'));
  if (!document.querySelector('dialog[open]')) screen.focus({ preventScroll: true });
  scrollTo({ top: scrolled.get(where) ?? 0, behavior: 'instant' });
}

/** One sentence for the person; a mistake of the page itself goes to the console too. */
function sayProblem(problem) {
  if (problem instanceof api.ApiError) return problem.message;
  console.error(problem);
  return 'V\u00a0aplikaci nastala chyba.';
}

/**
 * After a mistake of the page all is read from the server again: what it
 * stumbled on may be remembered, and then it would stumble every time.
 */
function tryAgain(problem) {
  if (!(problem instanceof api.ApiError)) {
    forgetCopies();
    diary.forget();
    repertoire.forget();
    questions.forget();
    questions.recall();
  }
  return shownAddress === null ? begin() : route();
}

function failed(problem) {
  return h('section', { class: 'account' },
    h('h1', {}, 'Nejde to načíst'),
    h('p', {}, sayProblem(problem)),
    h('button', { type: 'button', class: 'primary', onclick: () => tryAgain(problem) }, 'Zkusit znovu'),
    session && address() !== '' && h('p', {}, h('a', { href: '#/' }, 'Na dnešek')));
}

/** What stands over a screen that is shown but could not load the rest, or null. */
let unloaded = null;
/** What the screen shows stays there: the camera works, and so does what is half written. */
function tellLoaded(problem) {
  const text = problem && sayProblem(problem);
  if (text && unloaded?.dataset.problem === text) return;
  unloaded?.remove();
  unloaded = text && h('div', { class: 'unloaded', role: 'alert', 'data-problem': text },
    h('p', {}, h('strong', {}, 'Nejde to načíst. '), text),
    h('button', { type: 'button', onclick: () => tryAgain(problem) }, 'Zkusit znovu'));
  if (unloaded) screen.prepend(unloaded);
}

function route() {
  if (!session) return Promise.resolve();
  // The way back may come sooner than the next look at the clock.
  turnDay();
  const where = address();
  const [pattern, view] = PAGES.find(([one]) => one.test(where));
  const parts = where.match(pattern).slice(1);
  // The overview opened for the weight finds it by itself.
  if (FROM_THE_TOP.has(pattern) || (pattern === ROUTES.overview && parts[0])) scrolled.delete(where);
  return show((signal) => view(parts, { session: () => session, signal, guard: (ask) => { mayLeave = ask; }, rename, restart: route, check }), where);
}

/** The shown screen stays as it is, under the address that leads back to what it shows now. */
function rename(hash) {
  history.replaceState(null, '', hash);
  shownAddress = address();
  scrolled.set(shownAddress, scrollY);
}

/** Is somebody just deciding whether to leave the screen? */
let isDeciding = false;
/** The address has changed: by a link, or by the way back of the browser. */
async function moved() {
  renewAddress();
  if (!mayLeave) {
    await route();
    return;
  }
  // Two steps back at once may end where the screen is; drawn anew it would lose what is written.
  if (address() === shownAddress) return;
  // Until it is decided the screen stays, and its address too.
  history.pushState(null, '', `#/${shownAddress}`);
  // One question is enough, however many times somebody goes back meanwhile.
  if (isDeciding) return;
  isDeciding = true;
  try {
    if (!await mayLeave()) return;
  } finally {
    isDeciding = false;
  }
  mayLeave = null;
  history.back();
}

/** Nothing of one person may be shown to the next one. */
function forgetPerson() {
  diary.forget();
  questions.forget();
  person.forget();
  repertoire.forget();
  products.forget();
  forgetWritten();
  forgetOthers();
}

/** Whose things the page still knows; outlives the session. */
let known = null;
/** From now on the page is for this person, or for nobody until the server says for whom. */
function use(next) {
  const user = next?.user.id ?? null;
  session = next;
  api.actFor(user);
  rememberFor(user);
  if (user === null) return;
  if (known !== null && known !== user) forgetPerson();
  known = user;
}

/**
 * What the model may be asked: `available` for this account now, `isOff` when
 * the server could but an administrator lets this account ask nothing. `thorough`
 * has the kinds of work for which "Zkusit přesněji" really means more, each
 * with why: 'model' or 'effort'. `costs` as the server expects them.
 */
const analysesOf = ({ available, limit, spent, thorough, costs }) => ({ available: available && limit > 0, isOff: available && limit === 0, limit, spent, thorough, costs });

/** Follows what the server says about the login. */
async function follow(state) {
  if (state.state !== 'in') {
    expired ||= session !== null;
    use(null);
    stopSending();
    forgetPerson();
    const asked = { expired, told, ...state };
    told = null;
    await show(() => (state.state === 'setup' ? firstAccount(begin, asked) : login(begin, asked)));
    return;
  }
  const analyses = analysesOf(state.analyses);
  const same = session?.user.id === state.user.id && session.analyses.available === analyses.available && Boolean(session.analyses.isOff) === analyses.isOff && session.google === state.google
    && session.product_search === state.product_search;
  expired = false;
  told = null;
  // The day of the phone is the one the person lives in; its zone may be
  // ahead of the server's.
  use({ ...state, analyses, today: session?.today ?? now().date });
  startSending(state.user.id);
  if (!remembered('chosen') && await chooseDiet()) return;
  remember('session', session);
  if (!same) await route();
}

/** Once for each account: shall the app watch the fat? True while it asks. */
async function chooseDiet() {
  const stored = await person.loadPerson();
  if (stored.revision > 0) {
    remember('chosen', true);
    return false;
  }
  await show(() => firstChoice(stored, async () => {
    remember('chosen', true);
    remember('session', session);
    await route();
  }));
  return true;
}

/** After a login, a logout and at the first start: nothing is known. */
function begin() {
  use(null);
  shownAddress = null;
  return check();
}

/** The server no longer knows who was logged in. */
function lost() {
  expired ||= session !== null;
  return begin();
}

/** The next person starts at the day, not in the settings. */
function leave() {
  expired = false;
  history.replaceState(null, '', '#/');
  return begin();
}

let checks = 0;
/** Asks who is logged in and follows the answer. */
async function check() {
  checks += 1;
  const turn = checks;
  try {
    const state = await api.session();
    // An answer that was overtaken may be about the login before.
    if (turn === checks) await follow(state);
  } catch (problem) {
    if (turn !== checks) return;
    if (problem instanceof api.LoginNeeded) await lost();
    // Without a signal the last known state stays; the screen says so.
    else if (shownAddress === null || !problem.passing) await show(() => { throw problem; });
  }
}

/** Where to go on after the way to Google, unless it began at a screen that waits, and what to say there. */
const AFTER_GOOGLE = { link: ['/#/google', 'Google je připojený.'], proof: ['/#/settings', 'Potvrzeno na 5\u00a0minut. Teď to můžeš udělat.'] };

/** The browser comes from Google. Nothing is known about who logs in, not even whether it is who was here before. */
async function comeBack(brought) {
  await show(() => h('section', { class: 'account' }, h('h1', {}, 'Jídelníček'), h('p', { role: 'status' }, 'Dokončuju přihlášení…')));
  const { done, problem } = await finish(brought);
  known = remembered('session')?.user.id ?? null;
  if (done === 'login') {
    await begin();
    return;
  }
  const left = leftScreen();
  const [usual, words] = AFTER_GOOGLE[done] ?? [];
  const where = left ?? usual;
  if (where) history.replaceState(null, '', where);
  // Whoever is logged in goes on, for others the login screen says it. By the
  // way back of the browser one gets here for nothing, so that is no trouble.
  const isTrouble = problem && !(known !== null && problem.code === 'lost_attempt');
  told = (isTrouble ? problem.message : words) ?? 'Přihlášení přes Google se nedokončilo.';
  if (known !== null) notice(told);
  start();
}

function start() {
  renewAddress();
  const last = remembered('session');
  if (!last) {
    begin();
    return;
  }
  // The camera is ready at once, also where the server cannot be reached.
  use({ ...last, today: now().date });
  diary.recall();
  questions.recall();
  person.recall();
  repertoire.recall();
  startSending(last.user.id);
  // First the screen, so that a failed check finds something already shown.
  route().then(check);
}

/** Midnight comes also while the app is open. True when it is another day than the last time. */
function turnDay() {
  const { date } = now();
  if (session.today === date) return false;
  session.today = date;
  document.dispatchEvent(new Event('newday'));
  return true;
}

/** Does `work` when no tap is under way, unless the tap has led elsewhere. */
async function onceUntouched(work) {
  const where = shownAddress;
  await untouched();
  if (session && shownAddress === where) work();
}

function checkDay() {
  if (session && turnDay()) drawDayAnew();
}
/** Not over a sheet: the tap that has just ended may have opened it. */
function drawDayAnew() {
  // Other screens may have something half written, and do not need it.
  if (shownAddress === null || (shownAddress !== '' && !ROUTES.day.test(shownAddress))) return;
  onceUntouched(() => { if (document.querySelector('dialog')) setTimeout(drawDayAnew, SHEET_MS); else route(); });
}

addEventListener('hashchange', moved);
document.addEventListener('loaded', ({ detail: problem }) => onceUntouched(() => tellLoaded(problem)));
setInterval(checkDay, DAY_CHECK_MS);
addEventListener('scroll', () => { if (shownAddress !== null) scrolled.set(shownAddress, scrollY); }, { passive: true });
history.scrollRestoration = 'manual';
queue.addEventListener('logout', () => check());
// Then the buttons for photos have to go.
document.addEventListener('notallowed', () => { if (session?.analyses.available) check(); });
queue.addEventListener('spared', ({ detail: { job } }) => notice(`Jídlo ${named(job.what.title)} se mezitím změnilo, proto zůstalo.`));
// Another tab has logged somebody in or out: they share the login.
addEventListener('storage', () => { if (session && remembered('session')?.user.id !== session.user.id) check(); });
queue.addEventListener('sent', ({ detail: { job, result } }) => {
  if (job.kind === 'dish' && !isSame(result.portion, job.factor)) notice(`Už to bylo zapsané z jiného telefonu: ${portionName(result.portion)}. Zůstalo to tak.`);
});
// Another device may have changed the password.
document.addEventListener('visibilitychange', () => {
  if (document.hidden || !session) return;
  checkDay();
  check();
});

// Errors of actions that a screen did not handle itself.
addEventListener('unhandledrejection', (event) => {
  const problem = event.reason;
  if (!(problem instanceof api.ApiError)) return;
  event.preventDefault();
  // The one who is logged in now is let in, not asked for a password.
  if (problem instanceof api.OtherUser) check();
  else if (problem instanceof api.LoginNeeded) lost();
  else notice(problem.message);
});

const brought = broughtBack();
if (brought) comeBack(brought);
else start();
watchVersions(() => mayLeave !== null);
