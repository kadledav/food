// Makes a photo small in the phone. What is drawn on a canvas is already
// turned the right way up, and nothing but the picture leaves it: no place,
// no time.

import { ApiError } from './api.js';

const LARGE = { side: 1280, bytes: 600_000 };
const SMALL = { side: 400, bytes: 40_000 };
const QUALITIES = [0.82, 0.7, 0.55, 0.4];

/**
 * Resolves to JPEGs {small, large}, of at most so many `bytes` together. `opened` gets the whole photo before it is made small, for as long as it runs.
 * Without it the memory of the large one is free at the end: more of them may follow.
 */
export async function reduced(file, opened = null, bytes = LARGE.bytes + SMALL.bytes) {
  const address = URL.createObjectURL(file);
  const image = new Image();
  let canvas = null;
  try {
    image.src = address;
    await image.decode().catch(() => {
      throw new ApiError('Tenhle soubor se nedá otevřít jako fotka. Zkus jinou.', 422);
    });
    opened?.(image);
    canvas = drawn(image, image.naturalWidth, image.naturalHeight, LARGE.side);
    const large = await jpeg(canvas, bytes - SMALL.bytes);
    const small = await jpeg(drawn(canvas, canvas.width, canvas.height, SMALL.side), SMALL.bytes);
    return { small, large };
  } finally {
    // Safari would keep both until it gets to cleaning up.
    if (canvas) canvas.width = 0;
    if (!opened) image.removeAttribute('src');
    URL.revokeObjectURL(address);
  }
}

function drawn(source, width, height, side) {
  const scale = Math.min(1, side / Math.max(width, height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const context = canvas.getContext('2d');
  // JPEG has no transparency; without this it would turn black.
  context.fillStyle = 'white';
  context.fillRect(0, 0, canvas.width, canvas.height);
  context.imageSmoothingQuality = 'high';
  context.drawImage(source, 0, 0, canvas.width, canvas.height);
  return canvas;
}

async function jpeg(canvas, bytes) {
  for (const quality of QUALITIES) {
    const blob = await new Promise((resolve) => { canvas.toBlob(resolve, 'image/jpeg', quality); });
    if (blob && blob.size <= bytes) return blob;
  }
  // Very fine detail everywhere; a smaller picture is still good enough.
  const smaller = Math.round(Math.max(canvas.width, canvas.height) * 0.75);
  return jpeg(drawn(canvas, canvas.width, canvas.height, smaller), bytes);
}
