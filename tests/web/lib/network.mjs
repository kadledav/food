// A real HTTP proxy between the browser and the app. It loses, holds, delays
// or cuts what its rules say, as a bad network does.

import http from 'node:http';

import { sleep } from './time.mjs';

/** For how long nothing may be asked before the page counts as settled. */
const QUIET_MS = 150;

/**
 * What a rule can do with a request:
 *   cut     the app never gets it, the connection breaks
 *   hold    the app never gets it, there is no answer at all
 *   lose    the app gets it, its answer does not arrive
 *   late    the app gets it only after `ms`, its answer does not arrive
 *   slow    the answer arrives after `ms`
 *   refuse  answered here with 422
 *   clash   answered here with 409, as when something else is just being done
 *   limit   answered here with 429 in plain text, as a proxy in front of the app does
 */
export async function startNetwork(appPort) {
  const network = {
    rules: [],
    /** Everything asked so far as "GET /path". */
    seen: [],
    /** The URL of the last request, with its query. */
    lastUrl: '',
    /** No signal: every request to the API breaks. */
    down: false,
    /** Every answer of the API takes so much longer. */
    delay: 0,
    /** So many bytes a second for all answers together, 0 for as many as can be. */
    speed: 0,
    /** Requests that the app itself did not answer: nothing that a test has asked for. */
    unanswered: [],
    /** Changes a body on its way to the browser: (path, text) => text, null leaves it. */
    rewrite: null,
  };
  let running = 0;
  let lastChange = Date.now();

  /** The next `times` requests of the method whose URL matches get the action. */
  network.rule = (method, pattern, action, times = 1, ms = 0) => {
    const rule = { method, pattern, action, times, ms, hits: 0 };
    network.rules.push(rule);
    return rule;
  };
  network.clear = () => {
    network.rules = [];
    network.down = false;
    network.delay = 0;
    network.speed = 0;
  };
  /** Until the page has asked for nothing for a moment. What a rule holds or slows down is not waited for. */
  network.quiet = async (limit = 5000) => {
    const end = Date.now() + limit;
    const from = Date.now();
    while (Date.now() < end && (running > 0 || Date.now() - Math.max(lastChange, from) < QUIET_MS)) await sleep(15);
  };

  /** The line on which the pieces of all slow answers take turns. */
  let line = Promise.resolve();
  const trickle = async (response, content) => {
    const PIECE = 2500;
    for (let from = 0; from < content.length; from += PIECE) {
      line = line.then(() => sleep(1000 * PIECE / (network.speed || Infinity)));
      await line;
      response.write(content.subarray(from, from + PIECE));
    }
  };

  const pass = async (request, response, body) => {
    const cut = () => response.socket?.destroy();
    const isApi = request.url.startsWith('/api');
    network.seen.push(`${request.method} ${request.url.replace(/\?.*/, '')}`);
    network.lastUrl = request.url;
    if (network.down && isApi) return cut();
    const rule = network.rules.find(({ times, method, pattern }) => times > 0 && method === request.method && pattern.test(request.url));
    if (rule) {
      rule.times--;
      rule.hits++;
    }
    const action = rule?.action;
    if (action === 'cut') return cut();
    if (action === 'hold') return undefined;
    if (action === 'refuse' || action === 'clash') {
      response.writeHead(action === 'clash' ? 409 : 422, { 'content-type': 'application/json' });
      return response.end(JSON.stringify({ message: 'Tohle server nevezme.' }));
    }
    if (action === 'limit') {
      response.writeHead(429, { 'content-type': 'text/plain' });
      return response.end('Too Many Requests');
    }
    const isAwaited = !rule && !network.delay;
    if (isAwaited) running++;
    try {
      if (action === 'late') await sleep(rule.ms);
      const answer = await ask(appPort, request, body);
      if (action === 'lose' || action === 'late') return cut();
      if (action === 'slow') await sleep(rule.ms);
      if (network.delay && isApi) await sleep(network.delay);
      const headers = { ...answer.headers };
      let content = answer.body;
      const rewritten = network.rewrite && await network.rewrite(request.url, content.toString());
      if (rewritten) content = Buffer.from(rewritten);
      delete headers['transfer-encoding'];
      const hasLength = request.method !== 'HEAD' && ![204, 304].includes(answer.status);
      if (hasLength) headers['content-length'] = content.length;
      else delete headers['content-length'];
      response.writeHead(answer.status, headers);
      if (!network.speed) return response.end(content);
      await trickle(response, content);
      return response.end();
    } catch (error) {
      network.unanswered.push(`${request.method} ${request.url}: ${error.code ?? error.message}`);
      return cut();
    } finally {
      if (isAwaited) running--;
      lastChange = Date.now();
    }
  };

  const server = http.createServer((request, response) => {
    const parts = [];
    lastChange = Date.now();
    request.on('error', () => {});
    response.on('error', () => {});
    request.on('data', (part) => parts.push(part));
    request.on('end', () => pass(request, response, Buffer.concat(parts)));
  });
  // Else it would close a quiet connection just when the browser uses it again.
  server.keepAliveTimeout = 120_000;
  await new Promise((resolve) => { server.listen(0, '127.0.0.1', resolve); });
  network.url = `http://127.0.0.1:${server.address().port}`;
  network.close = () => {
    server.closeAllConnections();
    server.close();
  };
  return network;
}

function ask(port, { method, url, headers }, body) {
  return new Promise((resolve, reject) => {
    const request = http.request({ host: '127.0.0.1', port, method, path: url, headers }, (answer) => {
      const parts = [];
      answer.on('data', (part) => parts.push(part));
      answer.on('error', reject);
      answer.on('end', () => resolve({ status: answer.statusCode, headers: answer.headers, body: Buffer.concat(parts) }));
    });
    request.on('error', (error) => {
      // The app has closed a quiet connection just when it was used again: it never saw this request.
      if (request.reusedSocket && error.code === 'ECONNRESET') ask(port, { method, url, headers }, body).then(resolve, reject);
      else reject(error);
    });
    request.end(body);
  });
}
