// Finds a barcode in a photo or in front of the camera. Everything happens in
// the phone: by its own reader where the browser has one, else by ours.

import { codeOf } from './barcode.js';
import { remember, remembered } from './device.js';

const FORMATS = ['ean_13', 'ean_8', 'upc_a', 'upc_e'];
/** A picture so large still shows a small code, and is read soon. */
const SIDE = 1600;
/** How long one picture of the camera may be read, and the pause after it. */
const GLANCE_MS = 250;
const PAUSE_MS = 80;
/** Without a picture for so long, the camera is taken: a call, or another app. */
const MUTED_MS = 2000;
/** The worker that does not answer so long after its time is broken. */
const GRACE_MS = 2000;

let reader;
/** The reader of the browser, or null: iPhones have none. */
const ownReader = () => {
  reader ??= (async () => {
    try {
      const known = await globalThis.BarcodeDetector.getSupportedFormats();
      return FORMATS.every((format) => known.includes(format)) ? new globalThis.BarcodeDetector({ formats: FORMATS }) : null;
    } catch {
      return null;
    }
  })();
  return reader;
};

let worker = null;
let turn = 0;
/** Asks the worker; nothing is found also when it does not answer. */
function asked({ data, width, height }, patience) {
  worker ??= new Worker('/js/barcode-worker.js', { type: 'module' });
  turn += 1;
  const id = turn;
  const used = worker;
  return new Promise((resolve) => {
    const ending = new AbortController();
    const end = (found) => {
      clearTimeout(limit);
      ending.abort();
      resolve(found);
    };
    const broken = () => {
      used.terminate();
      if (worker === used) worker = null;
      end([]);
    };
    const limit = setTimeout(broken, patience + GRACE_MS);
    used.addEventListener('message', ({ data: answer }) => { if (answer.id === id) end(answer.found); }, { signal: ending.signal });
    used.addEventListener('error', broken, { signal: ending.signal });
    used.postMessage({ id, points: data, width, height, patience }, [data.buffer]);
  });
}

/** The longest side of what the browser has found; a code is longer than it is high. */
const longest = (corners) => Math.max(...corners.map(({ x, y }, index) => {
  const next = corners[(index + 1) % corners.length];
  return Math.hypot(next.x - x, next.y - y);
}));

let before = Promise.resolve();
/** One picture after another: each has its own time, and none ends the reading of the other. */
function inTurn(work) {
  const mine = before.then(work);
  before = mine.catch(() => {});
  return mine;
}

/** What `readBarcodes` says of `image` (ImageData, which is used up). */
const codesIn = (image, patience) => inTurn(async () => {
  const { width } = image;
  const own = await ownReader();
  const found = own ? await own.detect(image).catch(() => []) : [];
  const codes = new Map();
  for (const { rawValue, format, cornerPoints } of found) {
    const code = codeOf(rawValue, format === 'upc_e');
    if (code) codes.set(code, Math.max(codes.get(code) ?? 0, longest(cornerPoints) / width));
  }
  if (codes.size > 0) return [...codes].map(([code, share]) => ({ code, share })).sort((a, b) => b.share - a.share);
  return asked(image, patience);
});

/** One canvas for all: phones are slow to take a large one back. */
let canvas = null;
/** The points of what can be drawn, not larger than `SIDE`. */
function pointsOf(source, width, height) {
  const scale = Math.min(1, SIDE / Math.max(width, height));
  canvas ??= document.createElement('canvas');
  const [wide, high] = [Math.round(width * scale), Math.round(height * scale)];
  if (canvas.width !== wide || canvas.height !== high) Object.assign(canvas, { width: wide, height: high });
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.drawImage(source, 0, 0, wide, high);
  return context.getImageData(0, 0, wide, high);
}

/** The codes in an opened photo as `readBarcodes` says them, within `patience` milliseconds or so. */
export async function codesInImage(image, patience) {
  try {
    return await codesIn(pointsOf(image, image.naturalWidth, image.naturalHeight), patience);
  } catch (problem) {
    // Only a help; without it the photo is a photo.
    console.error(problem);
    return [];
  }
}

/** Is there a camera that a page may show? */
export const hasCamera = () => Boolean(navigator.mediaDevices?.getUserMedia);

/** The camera on the back; with more of them the one that was found to see the nearest. */
function openCamera() {
  const nearest = remembered('camera');
  return navigator.mediaDevices.getUserMedia({
    audio: false,
    video: { facingMode: 'environment', width: { ideal: 1920 }, height: { ideal: 1080 }, ...(nearest && { deviceId: { ideal: nearest } }) },
  });
}

const nearestFocus = (capable) => capable.getCapabilities?.().focusDistance?.min ?? Infinity;
/**
 * iPhones may give a lens that is not sharp from near, and their cameras can be
 * told apart only after the permission. The better one is for the next time:
 * now it would mean to ask for the permission once more.
 */
async function rememberNearest(track) {
  try {
    const cameras = (await navigator.mediaDevices.enumerateDevices())
      .filter((device) => device.kind === 'videoinput' && device.getCapabilities?.().facingMode?.includes('environment'));
    const [best] = cameras.sort((a, b) => nearestFocus(a) - nearestFocus(b));
    if (best && nearestFocus(best) < nearestFocus(track)) remember('camera', best.deviceId);
  } catch {
    // Only a help.
  }
}

/**
 * Shows the camera in `video` until `signal` ends or a code is found, which is
 * given to `found` once. `several` is called when there are more of them in the
 * picture, `lost(isLost)` when the camera stops giving it, and when it gives it
 * again. Rejects when there is no camera, or it is not allowed.
 */
export async function watchCamera(video, { found, several, lost }, signal) {
  let stream = null;
  let isLost = false;
  let timer = 0;
  const tell = (now) => {
    if (now === isLost || signal.aborted) return;
    isLost = now;
    lost(isLost);
  };
  const release = (one) => { for (const track of one?.getTracks() ?? []) track.stop(); };
  const stop = () => {
    clearTimeout(timer);
    release(stream);
    stream = null;
    video.srcObject = null;
  };
  /** Does the camera give the picture? */
  const check = () => {
    clearTimeout(timer);
    const [track] = stream.getVideoTracks();
    if (track.readyState === 'ended') tell(true);
    else if (track.muted) timer = setTimeout(tell, MUTED_MS, true);
    else {
      tell(false);
      // Refused only when it was stopped meanwhile.
      video.play().catch(() => {});
    }
  };
  /** Grows with each change of what is wanted: the camera may come only after it. */
  let turn = 0;
  const open = async () => {
    turn += 1;
    const mine = turn;
    const opened = await openCamera();
    if (mine !== turn || signal.aborted || document.hidden) {
      release(opened);
      return;
    }
    stop();
    stream = opened;
    const [track] = opened.getVideoTracks();
    for (const type of ['ended', 'mute', 'unmute']) track.addEventListener(type, () => { if (stream === opened) check(); }, { signal });
    video.srcObject = opened;
    check();
    rememberNearest(track);
  };
  signal.addEventListener('abort', stop);
  await open();
  // Nobody looks at a hidden page, so its camera is given back and the light goes out.
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) {
      turn += 1;
      stop();
    } else if (!stream) open().catch(() => tell(true));
  }, { signal });

  let last = null;
  const look = async () => {
    while (!signal.aborted) {
      if (stream && !isLost && video.videoWidth > 0) {
        const codes = await codesIn(pointsOf(video, video.videoWidth, video.videoHeight), GLANCE_MS);
        if (signal.aborted) return;
        if (codes.length > 1) several();
        // Twice the same: a wrong one is worse than none.
        if (codes.length === 1 && codes[0].code === last) {
          found(last);
          return;
        }
        if (codes.length > 0) last = codes.length === 1 ? codes[0].code : null;
      }
      await new Promise((resolve) => { setTimeout(resolve, PAUSE_MS); });
    }
  };
  look().catch((problem) => console.error(problem));
}
