// The only way the app creates DOM: text always ends up in text nodes, so
// nothing written by a person or the model can become markup.

/**
 * One action per tap: a listener that is still running ignores further clicks
 * and submits, and so does the second click of a double tap, which would land
 * on whatever the first one has just drawn there.
 */
function once(listener) {
  let running = false;
  return async (event) => {
    if (event.type === 'submit') event.preventDefault();
    if (running || (event.type === 'click' && event.detail > 1)) return;
    running = true;
    try {
      await listener(event);
    } finally {
      running = false;
    }
  };
}

/**
 * An element. `on…` attributes take listeners, `true` sets a bare attribute,
 * `false`, null and undefined leave it out. Empty children are skipped.
 */
export function h(tag, attrs = {}, ...children) {
  return build(document.createElement(tag), attrs, children);
}

function build(element, attrs, children) {
  for (const [name, value] of Object.entries(attrs)) {
    if (typeof value === 'function') {
      const type = name.slice(2).toLowerCase();
      element.addEventListener(type, type === 'click' || type === 'submit' ? once(value) : value);
    }
    else if (value === true) element.setAttribute(name, '');
    else if (value !== false && value != null) element.setAttribute(name, String(value));
  }
  for (const child of children.flat(3)) {
    if (child != null && child !== false) element.append(child);
  }
  return element;
}

/**
 * Replaces the content of `parent`. The keyboard focus stays on the control
 * with the same `data-focus`, and the page where it was scrolled to: Safari
 * goes to the top when most of the page is replaced.
 */
export function fill(parent, ...children) {
  const active = document.activeElement;
  const key = parent.contains(active) ? active.dataset.focus : undefined;
  const top = parent.isConnected ? scrollY : 0;
  parent.replaceChildren(...children.flat(3).filter((child) => child != null && child !== false));
  if (key) parent.querySelector(`[data-focus="${CSS.escape(key)}"]`)?.focus({ preventScroll: true });
  if (top > 0 && scrollY !== top) scrollTo({ top, behavior: 'instant' });
}

/**
 * Draws lists that are drawn again and again: the element of an item that did
 * not change stays the same one, so its picture does not blink and a tap that
 * is just happening is not lost.
 */
export function keeper(keyOf, draw) {
  let kept = new Map();
  return (items) => {
    kept = new Map(items.map((item) => {
      const shape = JSON.stringify(item);
      const old = kept.get(keyOf(item));
      return [keyOf(item), old?.shape === shape ? old : { shape, element: draw(item) }];
    }));
    return [...kept.values()].map(({ element }) => element);
  };
}

const ICONS = {
  camera: 'M4 8h3.2l1.5-2.5h6.6L16.8 8H20v11H4zM12 10a3.2 3.2 0 1 0 0 6.4 3.2 3.2 0 0 0 0-6.4Z',
  gallery: 'M4 5h16v14H4zM4 16l4.5-4.5 3.5 3.5 2.5-2.5L20 17M15.5 8.5v.01',
  search: 'M10.5 4.5a6 6 0 1 0 0 12 6 6 0 0 0 0-12ZM15 15l5 5',
  write: 'M5 19l.8-3.8L15.5 5.5l3 3L8.8 18.2zM13.5 7.5l3 3',
  ask: 'M4 5h16v11h-8l-4.5 3.5V16H4zM10 9a2 2 0 1 1 2.8 1.8c-.5.2-.8.5-.8 1M12 13.8v.01',
  barcode: 'M4 6v12M7.5 6v12M10 6v12M14 6v12M16.5 6v12M20 6v12',
  more: 'M6 12v.01M12 12v.01M18 12v.01',
  remove: 'M5 7h14M9.5 7V4.5h5V7M7 7l.8 12.5h8.4L17 7M10.3 10.5v5.5M13.7 10.5v5.5',
  open: 'M6 9.5l6 6 6-6',
  close: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
  calendar: 'M4 6h16v14H4zM4 10.5h16M8.5 3.5v4M15.5 3.5v4',
  chart: 'M4 4v16h16M8.5 16v-4M13 16V8M17.5 16v-6',
  settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4',
  back: 'M14.5 5.5 8 12l6.5 6.5',
  ok: 'M5 12.5l4.5 4.5L19 7.5',
  careful: 'M12 4 2.8 20h18.4zM12 10v4.5M12 17v.01',
  avoid: 'M8 3h8l5 5v8l-5 5H8l-5-5V8zM8.5 8.5l7 7M15.5 8.5l-7 7',
  waiting: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8v4.5l3 1.8',
  sending: 'M12 19V6M6.5 11 12 5.5 17.5 11',
  feeling: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM9.2 10v.01M14.8 10v.01M9 15.6c1.2-1.4 4.8-1.4 6 0',
  missing: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8v5M12 16v.01',
};

/** An element of a drawing, with the same attributes and children as `h`. */
export const svg = (tag, attrs, ...children) => build(document.createElementNS('http://www.w3.org/2000/svg', tag), attrs, children);

/** A line icon; decorative, the text next to it says the same. */
export const icon = (name) => svg('svg', { viewBox: '0 0 24 24', class: `icon icon-${name}`, 'aria-hidden': 'true' }, svg('path', { d: ICONS[name] }));

/** How to close each open sheet, from the lowest one. */
const sheets = new Map();

/** The question that is being asked, or only waits for what it needs, null without one. */
let pending = null;

/**
 * Asks something that takes a while before its sheet opens. There is one question at a time: any other sheet that
 * opens meanwhile, like the one about leaving, takes this one back, and so does a new screen. `ask` gets
 * the signal of that, for its waiting and for its sheets, and resolves then to its "neither".
 */
export async function question(ask) {
  pending?.abort();
  const mine = new AbortController();
  pending = mine;
  try {
    return await ask(mine.signal);
  } finally {
    if (pending === mine) pending = null;
  }
}

/** Closes all sheets without asking, but for those with something matching `kept`. */
export function closeSheets(kept) {
  pending?.abort();
  for (const [dialog, close] of sheets) if (!dialog.querySelector(kept)) close();
}

/**
 * A sheet over the screen; resolves when it closes. `content` gets two
 * functions: one closes it, the other one asks `mayLeave` first, which the
 * Escape key does too. A sheet with `mayLeave` ignores a tap beside it.
 * With `crossed` the way out is in the heading, and `beside` stands next to it.
 * `signal` is that of the `question` that it belongs to, and closes it.
 */
export function sheet(title, content, { mayLeave = null, crossed = false, beside = null, signal = null } = {}) {
  if (pending && pending.signal !== signal) pending.abort();
  if (signal?.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const dialog = h('dialog', { class: 'sheet', 'aria-label': title });
    let done = false;
    let asking = false;
    const close = () => {
      done = true;
      dialog.close();
    };
    signal?.addEventListener('abort', close);
    const leave = async () => {
      if (asking) return;
      asking = true;
      try {
        if (!mayLeave || await mayLeave()) close();
      } finally {
        asking = false;
      }
    };
    const inside = [content(close, leave)].flat();
    // The focus goes to the panel, unless there is something to write first.
    const writes = inside.some((part) => part?.querySelector?.('[autofocus]'));
    dialog.append(h('div', { class: 'sheet-panel', tabindex: -1, autofocus: !writes }, crossed ? h('div', { class: 'sheet-head' }, beside ? h('div', { class: 'sheet-name' }, h('h2', {}, title), beside) : h('h2', {}, title), h('button', { type: 'button', class: 'icon-only', 'aria-label': 'Zavřít', onclick: leave }, icon('close'))) : h('h2', {}, title), inside));
    // A browser asks by `cancel` only once and then closes on its own, so the
    // key is caught before it.
    dialog.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape' || event.isComposing) return;
      event.preventDefault();
      leave();
    });
    dialog.addEventListener('cancel', (event) => {
      if (event.target !== dialog) return;
      event.preventDefault();
      leave();
    });
    dialog.addEventListener('click', (event) => { if (event.target === dialog && !mayLeave) close(); });
    dialog.addEventListener('close', () => {
      if (!done && mayLeave && dialog.isConnected) {
        // The gesture back of a phone closes it without asking.
        dialog.showModal();
        leave();
        return;
      }
      // A notice shown over the sheet outlives it.
      const shown = dialog.querySelector('#notice');
      if (shown) document.body.append(shown);
      sheets.delete(dialog);
      dialog.remove();
      resolve();
    });
    document.body.append(dialog);
    sheets.set(dialog, close);
    dialog.showModal();
  });
}

/** Asks in a sheet; true when the person agreed. `more` is what else there is to choose. */
export async function confirmed(title, text, yes, no, { isDanger = true, more = null } = {}) {
  let agreed = false;
  await sheet(title, (close) => [
    h('p', {}, text),
    more,
    h('div', { class: 'actions' },
      h('button', { type: 'button', onclick: close }, no),
      h('button', { type: 'button', class: isDanger ? 'danger' : 'primary', onclick: () => { agreed = true; close(); } }, yes)),
  ]);
  return agreed;
}

/** The way out of a sheet without doing anything, the same and as the last thing in each. */
export const cancel = (leave) => h('button', { type: 'button', class: 'link sheet-cancel', onclick: leave }, 'Zrušit');

/**
 * Calls `keep` when the page may go away, until `signal` ends: a phone may never
 * come back to a hidden one, and Safari does not hide one that is only left.
 */
export function onLeaving(keep, signal) {
  document.addEventListener('visibilitychange', () => { if (document.hidden) keep(); }, { signal });
  addEventListener('pagehide', keep, { signal });
}

/** Tells a screen reader what has just appeared by itself. */
export const announce = (text) => { document.getElementById('announced').textContent = text; };

let noticeTimer = 0;

/** A short message at the bottom of the screen. */
export function notice(text) {
  const element = document.getElementById('notice');
  // An open sheet covers the rest of the page, so the notice has to be in it.
  const home = [...document.querySelectorAll('dialog[open]')].at(-1) ?? document.body;
  if (element.parentElement !== home) home.append(element);
  element.textContent = text;
  element.classList.add('shown');
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => element.classList.remove('shown'), 5000);
}
