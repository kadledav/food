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
/** The page was stale, or the thing is gone: load it again. */
export class Conflict extends ApiError {}

const ERRORS = { 401: LoginNeeded, 409: Conflict };
const PATIENCE_MS = 20_000;
/** The server lets a slow upload take three minutes. */
const UPLOAD_PATIENCE_MS = 200_000;

async function call(method, path, body, patience = PATIENCE_MS) {
  const json = body !== undefined && !(body instanceof Blob);
  let response;
  let data;
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers: json ? { 'Content-Type': 'application/json' } : {},
      body: json ? JSON.stringify(body) : body,
      signal: AbortSignal.timeout(patience),
    });
    if (response.status === 204) return null;
    data = await response.text();
  } catch {
    throw new ApiError('Server neodpovídá. Zkontroluj připojení.');
  }
  try {
    data = JSON.parse(data);
  } catch {
    // Some refusals come without a sentence; a half of an answer is none.
    if (response.ok) throw new ApiError('Odpověď serveru nedorazila celá.');
    data = null;
  }
  if (response.ok) return data;
  const message = data?.message ?? `Server požadavek odmítl (${response.status}).`;
  throw new (ERRORS[response.status] ?? ApiError)(message, response.status);
}

export const session = () => call('GET', '/session');
export const setUp = (code, name, password) => call('POST', '/setup', { code, name, password });
export const logIn = (name, password) => call('POST', '/login', { name, password });
export const logOut = () => call('POST', '/logout');
export const changePassword = (old, password) => call('PUT', '/password', { old, new: password });

export const profile = () => call('GET', '/profile');
export const saveProfile = (revision, profile) => call('PUT', '/profile', { revision, profile });

export const day = (date) => call('GET', `/days/${date}`);
export const statistics = (from, to) => call('GET', `/statistics?from=${from}&to=${to}`);

/** `meta` with its `key` makes a repetition safe; both pictures or none. */
function upload(path, meta, small, large) {
  const head = new TextEncoder().encode(JSON.stringify(meta));
  const body = new Blob(small ? [head, small, large] : [head]);
  return call('POST', `${path}?meta=${head.length}&thumb=${small?.size ?? 0}`, body, UPLOAD_PATIENCE_MS);
}
export const sendMeal = (meta, small, large) => upload('/entries/analyse', meta, small, large);
export const entry = (id) => call('GET', `/entries/${id}`);
/** `content` has a `key`, which makes a repetition safe. */
export const addEntry = (content) => call('POST', '/entries', content);
export const changeEntry = (id, content) => call('PUT', `/entries/${id}`, content);
export const removeEntry = (id) => call('DELETE', `/entries/${id}`);
export const analyseAgain = (id, request) => call('POST', `/entries/${id}/analyse`, request);
export const skipQuestion = (id, revision) => call('POST', `/entries/${id}/skip-question`, { revision });

/** "May I eat this?" */
export const sendQuestion = (meta, small, large) => upload('/queries', meta, small, large);
export const question = (id) => call('GET', `/queries/${id}`);
/** Twenty of them, older than the one with the id `before`. */
export const questions = (before) => call('GET', `/queries${before ? `?before=${before}` : ''}`);
export const removeQuestion = (id) => call('DELETE', `/queries/${id}`);
export const askAgain = (id, request) => call('POST', `/queries/${id}/analyse`, request);
/** Writes a dish into the diary; safe to repeat. */
export const eatDish = (id, position, request) => call('POST', `/queries/${id}/dishes/${position}/eat`, request);

export const photoAddress = ({ id, version }, size) => `/api/photos/${id}/${size}/${version}`;
