// Calls to the server. A failed call throws an ApiError with a Czech message
// that can be shown as it is.

export class ApiError extends Error {
  /** `status` is 0 when no answer came at all. */
  constructor(message, status = 0, code = null, stored = null) {
    super(message);
    this.status = status;
    /** Names a refusal that the page can do something about. */
    this.code = code;
    /** What the server has instead, if it says so. */
    this.stored = stored;
  }

  get unreachable() {
    return this.status === 0;
  }

  /** Nothing is wrong with the request; the same one may succeed later. */
  get passing() {
    return this.status === 0 || this.status === 429 || this.status >= 500;
  }
}
export class LoginNeeded extends ApiError {}
/** Somebody else is logged in than the one the request was for; nothing was done. */
export class OtherUser extends LoginNeeded {}
/** The page was stale, or the thing is gone: load it again. */
export class Conflict extends ApiError {}

const ERRORS = { 401: LoginNeeded, 409: Conflict };
/** For refusals of a proxy in front of the server, which knows no Czech. */
const WITHOUT_WORDS = { 429: 'Moc požadavků najednou. Počkej minutu a zkus to znovu.' };
const PATIENCE_MS = 20_000;
/** For an answer of hundreds of kB over a weak signal. */
const LARGE_PATIENCE_MS = 60_000;
/** The server lets a slow upload take three minutes. */
const UPLOAD_PATIENCE_MS = 200_000;

/** Whose data the page works with, null before the login. */
let owner = null;
/** From now on requests are for this user, and answers for another one are thrown away. */
export const actFor = (user) => { owner = user; };

/**
 * `cancel` is a signal that gives the request up, `user` the one it is for when
 * that is not simply who is here now: for somebody else nothing is sent.
 * `anybody` is for those that do not belong to a user, `asFile` gives the answer
 * as a File. In the calls below `sending` is {cancel, user}.
 */
async function call(method, path, body, { patience = PATIENCE_MS, cancel = null, user = owner, anybody = false, asFile = false } = {}) {
  const json = body !== undefined && !(body instanceof Blob);
  const whose = user;
  if (owner !== whose) throw new OtherUser('Mezitím se přihlásil někdo jiný.', 401);
  // One controller held right here: Safari may lose signals made by
  // AbortSignal.any and AbortSignal.timeout, and the request then never ends.
  const ending = new AbortController();
  const end = () => ending.abort();
  const limit = setTimeout(end, patience);
  cancel?.addEventListener('abort', end);
  if (cancel?.aborted) end();
  let response;
  let data;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers: { ...(json && { 'Content-Type': 'application/json' }), ...(whose !== null && !anybody && { 'Food-User': whose }) },
      body: json ? JSON.stringify(body) : body,
      signal: ending.signal,
    });
    data = await (asFile && response.ok ? response.blob() : response.text());
  } catch {
    throw new ApiError('Server neodpovídá. Zkontroluj připojení.');
  } finally {
    clearTimeout(limit);
    cancel?.removeEventListener('abort', end);
  }
  // The login may have changed while the answer was on its way.
  if (owner !== whose && !anybody) throw new OtherUser('Mezitím se přihlásil někdo jiný.', 401);
  if (response.status === 204) return null;
  if (data instanceof Blob) {
    const name = /filename="([^"]+)/.exec(response.headers.get('Content-Disposition') ?? '')?.[1];
    return new File([data], name ?? 'jidelnicek', { type: data.type.replace(/;.*/, '') });
  }
  try {
    data = JSON.parse(data);
  } catch {
    // Some refusals come without a sentence; a half of an answer is none.
    if (response.ok) throw new ApiError('Odpověď serveru nedorazila celá.');
    data = null;
  }
  if (response.ok) return data;
  if (data?.code === 'other_user') throw new OtherUser(data.message, response.status);
  const message = data?.message ?? WITHOUT_WORDS[response.status] ?? `Server požadavek odmítl (${response.status}).`;
  throw new (ERRORS[response.status] ?? ApiError)(message, response.status, data?.code ?? null, data?.stored ?? data?.item ?? data?.now ?? null);
}

export const session = () => call('GET', '/session', undefined, { anybody: true });
export const setUp = (code, name, password) => call('POST', '/setup', { code, name, password }, { anybody: true });
/** Refused with the code "code_needed" when the account wants a `code` too, and with "wrong_code". */
export const logIn = (name, password, code) => call('POST', '/login', { name, password, code }, { anybody: true });
export const logOut = () => call('POST', '/logout');
/** With `unlinkGoogle` the Google account no longer opens this one. */
/** With `unlinkGoogle` Google goes too, `code` of the second step is only for that. */
export const changePassword = (old, password, unlinkGoogle = false, { code } = {}) => call('PUT', '/password', { old, new: password, unlink_google: unlinkGoogle, code });
/** With `keys` the keys for shortcuts and for reading end too. */
export const logOutOthers = (keys) => call('POST', '/logout/others', { keys });

/** The second step of logging in: {state: "off" | "started" | "on", recovery_left, recovery_set, recovery_seen}. */
export const secondStep = () => call('GET', '/second-step');
/** The only answer with the `secret` for an authenticator app. Without a password where Google has proved who it is. */
export const startSecondStep = (password) => call('POST', '/second-step', { password });
/** The only answers with the codes of `recovery`, with the number of their `recovery_set`. */
export const confirmSecondStep = (code) => call('POST', '/second-step/confirm', { code });
export const renewRecoveryCodes = (proof) => call('POST', '/second-step/recovery', proof);
/** The person has the codes of this set. */
export const recoverySeen = (set) => call('POST', '/second-step/recovery/seen', { recovery_set: set });
export const endSecondStep = (proof) => call('POST', '/second-step/off', proof);

/**
 * Logging in by Google. The calls that begin something answer {address}, where
 * the browser has to go; it comes back with what `finishGoogle` wants. That
 * answers {done: "link" | "proof"}, or nothing after a login.
 */
export const startGoogle = () => call('POST', '/login/google', {}, { anybody: true });
export const setUpByGoogle = (code, name) => call('POST', '/setup/google', { code, name }, { anybody: true });
export const finishGoogle = (state, code) => call('POST', '/login/google/finish', { state, code }, { anybody: true });
export const linkGoogle = (proof) => call('POST', '/google/link', proof);
export const unlinkGoogle = (proof) => call('POST', '/google/unlink', proof);
/** Going to Google only to prove who one is. */
export const proveByGoogle = () => call('POST', '/google/prove', {});
/** The own one: {link: {email, used, since} | null, proved}, for how many seconds the last proof still holds. */
export const google = () => call('GET', '/google');

/** Accounts, for an administrator. */
export const accounts = () => call('GET', '/users');
/** `proof` of who does it, {password, code}, is needed for an administrator. */
export const addAccount = (name, password, role, proof) => call('POST', '/users', { name, password, role, proof });
/** The same where people log in only by Google, with the address of the account there. */
export const inviteAccount = (name, email, role, proof) => call('POST', '/users', { name, email, role, proof });
/** Which Google account opens it, `email` null for none. */
export const writeGoogle = (id, email, proof) => call('PUT', `/users/${id}/google`, { email, proof });
/** With a `proof` in the content when somebody becomes an administrator by it, or gets in again as one. */
export const changeAccount = (id, content) => call('PUT', `/users/${id}`, content);
/** `limit` null is the default of the server. */
export const limitAnalyses = (id, revision, limit) => call('PUT', `/users/${id}/daily-analyses`, { revision, limit });
/** Which model works for an account, and what there is to choose from. */
export const modelsOf = (id) => call('GET', `/users/${id}/models`);
export const chooseModels = (id, revision, setting) => call('PUT', `/users/${id}/models`, { revision, setting });
/** Numbers of all accounts for this week, and of the database. */
export const activity = () => call('GET', '/activity');
export const activityOf = (id) => call('GET', `/activity/${id}`);
/** The own use of the model. */
export const usage = () => call('GET', '/usage');
export const resetPassword = (id, password, proof) => call('PUT', `/users/${id}/password`, { password, proof });

/** Keys for shortcuts of an iPhone, as {id, name, created, used}. */
export const shortcutKeys = () => call('GET', '/shortcut-keys');
/** The only answer that has also the `secret` of the key. */
export const addShortcutKey = (wanted) => call('POST', '/shortcut-keys', wanted);
export const removeShortcutKey = (id) => call('DELETE', `/shortcut-keys/${id}`);

/** Keys with which a program reads the meals, as those for shortcuts and `ends`. */
export const readingKeys = () => call('GET', '/reading-keys');
/** The answer is the only one that has the `secret`. `given` is {days, proof}. */
export const addReadingKey = (wanted) => call('POST', '/reading-keys', wanted);
export const removeReadingKey = (id) => call('DELETE', `/reading-keys/${id}`);

export const profile = () => call('GET', '/profile');
export const saveProfile = (revision, profile) => call('PUT', '/profile', { revision, profile });

export const day = (date) => call('GET', `/days/${date}`);
export const statistics = (from, to) => call('GET', `/statistics?from=${from}&to=${to}`);
/** 13 weeks up to this day. */
export const quarter = (date) => call('GET', `/quarters/${date}`);
/** The balance of seven days up to this one. */
export const week = (date) => call('GET', `/weeks/${date}`);

export const weights = (from, to) => call('GET', `/weights/trend?from=${from}&to=${to}`);
/** Refused with the code "unusual_weight" until it is `sure`. */
/** `content` is {kg, sure, known}; refused when another one than `known` is stored. */
export const saveWeight = (date, content, sending) => call('PUT', `/weights/${date}`, content, sending);
export const removeWeight = (date, known, sending) => call('DELETE', `/weights/${date}`, { known }, sending);

/** The waist by days, and what the last one is next to the height, if that says anything. */
export const waists = (from, to) => call('GET', `/waists?from=${from}&to=${to}`);
/** `content` is {cm, sure, known}, as with a weight; the code is "unusual_waist". */
export const saveWaist = (date, content, sending) => call('PUT', `/waists/${date}`, content, sending);
export const removeWaist = (date, known, sending) => call('DELETE', `/waists/${date}`, { known }, sending);
/** Which weight is kept, an offer to do so, and whether the weight went away from it. */
export const keeping = () => call('GET', '/keeping');
export const acceptKeeping = (revision, kg) => call('POST', '/keeping/accept', { revision, kg });
/** `reached` is the target weight of the offer. */
export const refuseKeeping = (reached) => call('POST', '/keeping/refuse', { reached });
/** The person knows what the weighing of that day said. */
export const keepingTold = (date) => call('POST', '/keeping/told', { date });

/** The last finished week, from Monday to Sunday. */
export const summary = () => call('GET', '/summary');
/** Fiber, protein and regular meals. */
export const nourishment = (from, to) => call('GET', `/nourishment?from=${from}&to=${to}`);
/** What was eaten before troubles more often than at other times. */
export const patterns = (from, to) => call('GET', `/troubles/patterns?from=${from}&to=${to}`);
/** All of a printed page, at most 92 days. */
export const report = (from, to) => call('GET', `/report?from=${from}&to=${to}`);
/** A target that would fit what really happens with the weight, or why there is none. */
export const energy = () => call('GET', '/energy');
export const acceptEnergy = (revision, kcal) => call('POST', '/energy/accept', { revision, kcal });
export const refuseEnergy = () => call('POST', '/energy/refuse', {});

/** `meta` with its `key` makes a repetition safe; both pictures or none. */
/** `more` are the other photos of the same thing, each {small, large}: all of them go at once, or none. */
function upload(path, meta, { small, large, more = [] }, sending) {
  const head = new TextEncoder().encode(JSON.stringify(meta));
  const photos = small ? [{ small, large }, ...more] : [];
  const body = new Blob([head, ...photos.flatMap((one) => [one.small, one.large])]);
  const lengths = photos.length > 1 ? `photos=${photos.flatMap((one) => [one.small.size, one.large.size]).join()}` : `thumb=${small?.size ?? 0}`;
  return call('POST', `${path}?meta=${head.length}&${lengths}`, body, { patience: small ? UPLOAD_PATIENCE_MS : PATIENCE_MS, ...sending });
}
export const sendMeal = (meta, pictures, sending) => upload('/entries/analyse', meta, pictures, sending);
export const entry = (id, sending) => call('GET', `/entries/${id}`, undefined, sending);
/** `content` has a `key`, which makes a repetition safe. */
export const addEntry = (content, sending) => call('POST', '/entries', content, sending);
export const changeEntry = (id, content, sending) => call('PUT', `/entries/${id}`, content, sending);
/** With `revision` only as it was shown, else a Conflict with the code `entry_changed`. */
export const removeEntry = ({ id, revision = null }, sending) => call('DELETE', `/entries/${id}${revision === null ? '' : `?revision=${revision}`}`, undefined, sending);
/** Takes back whatever the request with this key made, or would still make. */
export const removeMade = (key, sending) => call('DELETE', `/keys/${key}`, undefined, sending);
export const analyseAgain = (id, request, sending) => call('POST', `/entries/${id}/analyse`, request, sending);
/** Everything as it was before the last correction by a sentence. */
export const undoCorrection = (id, revision) => call('POST', `/entries/${id}/undo-correction`, { revision });
/** `request` is {revision, position, apply}: a remembered value is used, or refused. */
export const settleProposal = (id, request) => call('POST', `/entries/${id}/proposal`, request);
/** The same food at another time; a `key` makes a repetition safe. */
export const copyEntry = (id, request, sending) => call('POST', `/entries/${id}/copy`, request, sending);
/** What it would do to the day if it was eaten again at {date, time}. Nothing is written. */
export const repeated = (id, { date, time }) => call('GET', `/entries/${id}/again?date=${date}&time=${time}`);
/** What was read from a package: `save` keeps it as an own food. */
export const settleLabel = (id, request) => call('POST', `/entries/${id}/label`, request);
/** So many `grams` of oil, butter or a dressing in a whole portion, over the estimate; null takes them back. */
export const setAddedFat = (id, request, sending) => call('POST', `/entries/${id}/added-fat`, request, sending);
/** A note for an analysis that has not started yet, else a Conflict. */
export const noteEntry = (id, { key, mode, note }, sending) => call('POST', `/entries/${id}/note`, { key, mode, note }, sending);
export const skipQuestion = (id, revision) => call('POST', `/entries/${id}/skip-question`, { revision });

/** Values that the person corrected once; they are offered at later meals. */
export const corrections = () => call('GET', '/corrections');
export const removeCorrection = (id) => call('DELETE', `/corrections/${id}`);

/** Marks a meal that did not agree; one that is marked already stays as it is. A `key` makes a repetition safe. */
export const markEntry = (id, about, sending) => call('POST', `/entries/${id}/trouble`, about, sending);
/** A trouble without a meal; a `key` makes a repetition safe. */
export const addTrouble = (content, sending) => call('POST', '/troubles', content, sending);
/** Those of both kinds, at most 366 days. */
export const troubles = (from, to) => call('GET', `/troubles?from=${from}&to=${to}`);
export const changeTrouble = (id, content, sending) => call('PUT', `/troubles/${id}`, content, sending);
export const removeTrouble = (id, sending) => call('DELETE', `/troubles/${id}`, undefined, sending);

/** "May I eat this?" */
export const sendQuestion = (meta, pictures, sending) => upload('/queries', meta, pictures, sending);
export const question = (id) => call('GET', `/queries/${id}`);
/** Twenty of them, older than the one with the id `before`. */
export const questions = (before) => call('GET', `/queries${before ? `?before=${before}` : ''}`);
export const removeQuestion = (id) => call('DELETE', `/queries/${id}`);
export const askAgain = (id, request) => call('POST', `/queries/${id}/analyse`, request);
/** Writes a dish into the diary; a `key` makes a repetition safe. */
export const eatDish = (id, position, request, sending) => call('POST', `/queries/${id}/dishes/${position}/eat`, request, sending);

/**
 * What a barcode stands for and whether it suits. `about` may have the moment
 * {date, time, meal} and what to judge: `amount`, and `flags` as a list.
 */
export function product(code, { flags, ...about } = {}, sending) {
  const asked = Object.entries(about).filter(([, value]) => value !== undefined && value !== '');
  // Empty is an answer: none of them.
  if (flags) asked.push(['flags', flags.join(',')]);
  return call('GET', `/barcodes/${code}${asked.length > 0 ? `?${new URLSearchParams(asked)}` : ''}`, undefined, sending);
}

/** Products by words: {state, message, products: [{code, name, quantity, unit, per_100}], credit}. Asks Open Food Facts, so never while typing. */
export const findProducts = (text) => call('POST', '/products/search', { text });

/** What is eaten again and again. */
export const recent = () => call('GET', '/recent');
/**
 * The same of a whole year, to be found by name: large, so only for who looks for something, and with more
 * time to come. Null when it is still the one of the `known` revision.
 */
export const eaten = (known = null) => call('GET', `/eaten${known === null ? '' : `?known=${known}`}`, undefined, { patience: LARGE_PATIENCE_MS });
/** {item}: the food of exactly this name as it was eaten the last time in that year, null when it was not. */
export const eatenItem = (name) => call('GET', `/eaten/item?name=${encodeURIComponent(name)}`);
/** What fits into the rest of today, for this kind of meal or for that of the present time. */
export const suggestions = (meal) => call('GET', `/suggestions${meal ? `?meal=${meal}` : ''}`);
export const meals = () => call('GET', '/meals');
/** `content` is {key, entry_id} or {key, items, draft_id}, and what else is known about it. */
export const saveMeal = (content) => call('POST', '/meals', content);
export const changeMeal = (id, content) => call('PUT', `/meals/${id}`, content);
export const removeMeal = (id) => call('DELETE', `/meals/${id}`);
/** What `portion` of it, eaten at {date, time}, would have and mean for the day. Nothing is written. */
export const mealPart = (id, { portion, date, time }, sending) => call('GET', `/meals/${id}?portion=${portion}&date=${date}&time=${time}`, undefined, sending);
export const eatMeal = (id, request, sending) => call('POST', `/meals/${id}/eat`, request, sending);
/** A recipe to be read from a text, a photo or both. It is not among the meals until the person saves it. */
export const sendRecipe = (meta, pictures, sending) => upload('/drafts', meta, pictures, sending);
export const recipe = (id) => call('GET', `/drafts/${id}`);
export const readRecipeAgain = (id, request) => call('POST', `/drafts/${id}/analyse`, request);
export const foods = (sending) => call('GET', '/foods', undefined, sending);
export const addFood = (content, sending) => call('POST', '/foods', content, sending);
export const changeFood = (id, content, sending) => call('PUT', `/foods/${id}`, content, sending);
export const removeFood = (id) => call('DELETE', `/foods/${id}`);

/** A file with everything written in these days; `format` is csv or json. */
export const exported = (format, from, to) => call('GET', `/export/${format}?from=${from}&to=${to}`, undefined, { patience: UPLOAD_PATIENCE_MS, asFile: true });

export const photoAddress = ({ id, version }, size) => `/api/photos/${id}/${size}/${version}`;
