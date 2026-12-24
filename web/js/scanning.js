// Finds a barcode in a photo or in front of the camera. Everything happens in
// the phone: by its own reader where the browser has one, else by ours.

import { codeOf } from './barcode.js';

const FORMATS = ['ean_13', 'ean_8', 'upc_a', 'upc_e'];
/** A picture so large still shows a small code, and is read soon. */
const SIDE = 1600;
/** How long one picture of the camera may be read, and the pause after it. */
const GLANCE_MS = 250;
const PAUSE_MS = 80;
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
/** Asks the worker; null also when it does not answer. */
function asked({ data, width, height }, patience) {
  worker ??= new Worker('/js/barcode-worker.js', { type: 'module' });
  turn += 1;
  const id = turn;
  const used = worker;
  return new Promise((resolve) => {
    const ending = new AbortController();
    const end = (code) => {
      clearTimeout(limit);
      ending.abort();
      resolve(code);
    };
    const broken = () => {
      used.terminate();
      if (worker === used) worker = null;
      end(null);
    };
    const limit = setTimeout(broken, patience + GRACE_MS);
    used.addEventListener('message', ({ data: answer }) => { if (answer.id === id) end(answer.code); }, { signal: ending.signal });
    used.addEventListener('error', broken, { signal: ending.signal });
    used.postMessage({ id, points: data, width, height, patience }, [data.buffer]);
  });
}

/** The code in `image` (ImageData, which is used up), or null. */
async function codeIn(image, patience) {
  const own = await ownReader();
  if (own) {
    const found = await own.detect(image).catch(() => []);
    // Two packages in one picture: nobody knows which one is meant.
    const codes = new Set(found.map(({ rawValue, format }) => codeOf(rawValue, format === 'upc_e')).filter(Boolean));
    if (codes.size > 0) return codes.size === 1 ? [...codes][0] : null;
  }
  return asked(image, patience);
}

/** The points of what can be drawn, not larger than `SIDE`. */
function pointsOf(source, width, height) {
  const scale = Math.min(1, SIDE / Math.max(width, height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  const context = canvas.getContext('2d', { willReadFrequently: true });
  context.drawImage(source, 0, 0, canvas.width, canvas.height);
  return context.getImageData(0, 0, canvas.width, canvas.height);
}

/** The code in an opened photo, or null within `patience` milliseconds or so. */
export async function codeInImage(image, patience) {
  try {
    return await codeIn(pointsOf(image, image.naturalWidth, image.naturalHeight), patience);
  } catch (problem) {
    // Only a help; without it the photo is a photo.
    console.error(problem);
    return null;
  }
}

/** Is there a camera that a page may show? */
export const hasCamera = () => Boolean(navigator.mediaDevices?.getUserMedia);

/**
 * Shows the camera in `video` until `signal` ends or a code is found, which
 * is given to `found` once. The camera is off while the page is hidden.
 * Rejects when there is none, or it is not allowed.
 */
export async function watchCamera(video, found, signal) {
  let stream = null;
  let last = null;
  const stop = () => {
    for (const track of stream?.getTracks() ?? []) track.stop();
    stream = null;
    video.srcObject = null;
  };
  const open = async () => {
    const opened = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: 'environment', width: { ideal: 1920 }, height: { ideal: 1080 } } });
    stop();
    stream = opened;
    if (signal.aborted || document.hidden) {
      stop();
      return;
    }
    video.srcObject = stream;
    // Refused only when it was stopped meanwhile.
    await video.play().catch(() => {});
  };
  const look = async () => {
    while (!signal.aborted) {
      if (stream && video.videoWidth > 0) {
        const code = await codeIn(pointsOf(video, video.videoWidth, video.videoHeight), GLANCE_MS);
        if (signal.aborted) return;
        // Twice the same: a wrong one is worse than none.
        if (code && code === last) {
          found(code);
          return;
        }
        last = code ?? last;
      }
      await new Promise((resolve) => { setTimeout(resolve, PAUSE_MS); });
    }
  };
  signal.addEventListener('abort', stop);
  await open();
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stop();
    else open().catch(() => {});
  }, { signal });
  look().catch((problem) => console.error(problem));
}
