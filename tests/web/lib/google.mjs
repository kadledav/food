// A stand-in for Google: a page where somebody chooses an account, and the
// address where the app changes the code for a token. It checks what Google
// checks. The page is on another site (localhost) than the app (127.0.0.1), as
// cookies care about that.

import { createHash, randomBytes } from 'node:crypto';
import http from 'node:http';

export const CLIENT_ID = '1-zkouska.apps.googleusercontent.com';
export const CLIENT_SECRET = 'zkusebni-tajemstvi-klienta';

/** Invented people. */
export const EVA = { sub: '1001', email: 'eva@example.com' };
export const PETR = { sub: '1002', email: 'petr@example.com' };
export const STRANGER = { sub: '1999', email: 'cizi@example.com' };

const hash = (text) => createHash('sha256').update(text).digest('base64url');

export async function startGoogle() {
  const google = {
    /** Who can be chosen on the page. */
    people: [EVA, PETR, STRANGER],
    /** 'silent': no answer to the app; a number: this status. */
    fails: null,
    /** Changes the claims of a token: (claims) => claims. */
    forge: null,
    /** The queries that browsers came with. */
    asked: [],
    /** How many codes were changed for tokens. */
    given: 0,
  };
  const codes = new Map();

  const choose = (query, response) => {
    const links = google.people.map(({ sub, email }) => `<p><a href="/chosen?sub=${sub}&${query}">${email}</a></p>`).join('');
    response.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    response.end(`<!doctype html><meta name="viewport" content="width=device-width"><title>Google</title><h1>Vyber účet</h1>${links}<p><a href="/refused?${query}">Zrušit</a></p>`);
  };
  const back = (query, answer, response) => {
    const address = new URL(query.get('redirect_uri'));
    for (const [name, value] of Object.entries({ state: query.get('state'), ...answer })) address.searchParams.set(name, value);
    response.writeHead(302, { location: address.href });
    response.end();
  };
  const change = (form, response) => {
    const known = codes.get(form.get('code'));
    codes.delete(form.get('code'));
    const say = (status, content) => {
      response.writeHead(status, { 'content-type': 'application/json' });
      response.end(JSON.stringify(content));
    };
    if (form.get('client_id') !== CLIENT_ID || form.get('client_secret') !== CLIENT_SECRET) return say(401, { error: 'invalid_client' });
    if (!known || known.query.get('redirect_uri') !== form.get('redirect_uri') || known.query.get('code_challenge') !== hash(form.get('code_verifier') ?? '')) return say(400, { error: 'invalid_grant' });
    google.given++;
    const now = Math.floor(Date.now() / 1000);
    const claims = { iss: 'https://accounts.google.com', aud: CLIENT_ID, azp: CLIENT_ID, iat: now, exp: now + 3600, nonce: known.query.get('nonce'), email_verified: true, ...known.person };
    const part = (content) => Buffer.from(JSON.stringify(content)).toString('base64url');
    return say(200, { access_token: 'nepouzije-se', token_type: 'Bearer', expires_in: 3599, scope: 'openid email', id_token: `${part({ alg: 'RS256' })}.${part(google.forge?.(claims) ?? claims)}.c2ln` });
  };

  const server = http.createServer((request, response) => {
    const { pathname, searchParams: query } = new URL(request.url, 'http://localhost');
    if (pathname === '/auth') {
      google.asked.push(query);
      response.writeHead(302, { location: `http://localhost:${google.port}/choose?${query}` });
      response.end();
    } else if (pathname === '/choose') choose(query, response);
    else if (pathname === '/chosen') {
      const code = randomBytes(12).toString('hex');
      codes.set(code, { query, person: google.people.find(({ sub }) => sub === query.get('sub')) });
      back(query, { code }, response);
    } else if (pathname === '/refused') back(query, { error: 'access_denied' }, response);
    else if (pathname === '/token') {
      const parts = [];
      request.on('data', (part) => parts.push(part));
      request.on('end', () => {
        if (google.fails === 'silent') return;
        if (google.fails) {
          response.writeHead(google.fails);
          response.end('nic');
          return;
        }
        change(new URLSearchParams(Buffer.concat(parts).toString()), response);
      });
    } else {
      response.writeHead(404);
      response.end();
    }
  });
  await new Promise((resolve) => { server.listen(0, resolve); });
  google.port = server.address().port;
  google.url = `http://127.0.0.1:${google.port}`;
  google.stop = () => {
    server.closeAllConnections();
    server.close();
  };
  return google;
}
