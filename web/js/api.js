// Calls to the server. A failed call throws an ApiError with a Czech message
// that can be shown as it is.

export class ApiError extends Error {
  /** `status` is 0 when no answer came at all. */
  constructor(message, status = 0) {
    super(message);
    this.status = status;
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
const PATIENCE_MS = 20_000;
/** The server lets a slow upload take three minutes. */
const UPLOAD_PATIENCE_MS = 200_000;

/** Whose data the page works with, null before the login. */
let owner = null;
/** From now on requests are for this user, and answers for another one are thrown away. */
export const actFor = (user) => { owner = user; };

/** `cancel` is a signal that gives the request up, `anybody` is for those that do not belong to a user. */
async function call(method, path, body, { patience = PATIENCE_MS, cancel = null, anybody = false } = {}) {
  const json = body !== undefined && !(body instanceof Blob);
  const whose = owner;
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
    data = await response.text();
  } catch {
    throw new ApiError('Server neodpovídá. Zkontroluj připojení.');
  } finally {
    clearTimeout(limit);
    cancel?.removeEventListener('abort', end);
  }
  // The login may have changed while the answer was on its way.
  if (owner !== whose && !anybody) throw new OtherUser('Mezitím se přihlásil někdo jiný.', 401);
  if (response.status === 204) return null;
  try {
    data = JSON.parse(data);
  } catch {
    // Some refusals come without a sentence; a half of an answer is none.
    if (response.ok) throw new ApiError('Odpověď serveru nedorazila celá.');
    data = null;
  }
  if (response.ok) return data;
  if (data?.code === 'other_user') throw new OtherUser(data.message, response.status);
  const message = data?.message ?? `Server požadavek odmítl (${response.status}).`;
  throw new (ERRORS[response.status] ?? ApiError)(message, response.status);
}

export const session = () => call('GET', '/session', undefined, { anybody: true });
export const setUp = (code, name, password) => call('POST', '/setup', { code, name, password }, { anybody: true });
export const logIn = (name, password) => call('POST', '/login', { name, password }, { anybody: true });
export const logOut = () => call('POST', '/logout');
export const changePassword = (old, password) => call('PUT', '/password', { old, new: password });

export const profile = () => call('GET', '/profile');
export const saveProfile = (revision, profile) => call('PUT', '/profile', { revision, profile });

export const day = (date) => call('GET', `/days/${date}`);
export const statistics = (from, to) => call('GET', `/statistics?from=${from}&to=${to}`);

/** `meta` with its `key` makes a repetition safe; both pictures or none. */
function upload(path, meta, small, large, cancel) {
  const head = new TextEncoder().encode(JSON.stringify(meta));
  const body = new Blob(small ? [head, small, large] : [head]);
  return call('POST', `${path}?meta=${head.length}&thumb=${small?.size ?? 0}`, body, { patience: small ? UPLOAD_PATIENCE_MS : PATIENCE_MS, cancel });
}
export const sendMeal = (meta, { small, large, cancel }) => upload('/entries/analyse', meta, small, large, cancel);
export const entry = (id) => call('GET', `/entries/${id}`);
/** `content` has a `key`, which makes a repetition safe. */
export const addEntry = (content, cancel) => call('POST', '/entries', content, { cancel });
export const changeEntry = (id, content) => call('PUT', `/entries/${id}`, content);
export const removeEntry = (id, cancel) => call('DELETE', `/entries/${id}`, undefined, { cancel });
/** Takes back whatever the request with this key made, or would still make. */
export const removeMade = (key, cancel) => call('DELETE', `/keys/${key}`, undefined, { cancel });
export const analyseAgain = (id, request) => call('POST', `/entries/${id}/analyse`, request);
export const skipQuestion = (id, revision) => call('POST', `/entries/${id}/skip-question`, { revision });

/** "May I eat this?" */
export const sendQuestion = (meta, { small, large, cancel }) => upload('/queries', meta, small, large, cancel);
export const question = (id) => call('GET', `/queries/${id}`);
/** Twenty of them, older than the one with the id `before`. */
export const questions = (before) => call('GET', `/queries${before ? `?before=${before}` : ''}`);
export const removeQuestion = (id) => call('DELETE', `/queries/${id}`);
export const askAgain = (id, request) => call('POST', `/queries/${id}/analyse`, request);
/** Writes a dish into the diary; a `key` makes a repetition safe. */
export const eatDish = (id, position, request, cancel) => call('POST', `/queries/${id}/dishes/${position}/eat`, request, { cancel });

export const photoAddress = ({ id, version }, size) => `/api/photos/${id}/${size}/${version}`;
