// Pictures of barcodes, drawn here: a code on a table with other things around
// it, slanted, blurred and noisy as from a phone.

import fs from 'node:fs';
import zlib from 'node:zlib';

const LEFT = ['0001101', '0011001', '0010011', '0111101', '0100011', '0110001', '0101111', '0111011', '0110111', '0001011'];
const PARITY = ['000000', '001011', '001101', '001110', '010011', '011001', '011100', '010101', '010110', '011010'];
const inverted = (bits) => bits.replace(/./g, (bit) => 1 - bit);
const reversed = (bits) => [...bits].reverse().join('');

/** The dark and light modules of an EAN-13 or EAN-8. */
function modules(code) {
  const right = (digits) => [...digits].map((digit) => inverted(LEFT[digit])).join('');
  const left = code.length === 8
    ? [...code.slice(0, 4)].map((digit) => LEFT[digit])
    : [...code.slice(1, 7)].map((digit, at) => (PARITY[code[0]][at] === '1' ? reversed(inverted(LEFT[digit])) : LEFT[digit]));
  return `101${left.join('')}01010${right(code.slice(code.length === 8 ? 4 : 7))}101`;
}

/** Random numbers that are the same every time. */
function numbers(seed) {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let mixed = Math.imul(state ^ (state >>> 15), 1 | state);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

function blurred({ data, width, height }, sigma) {
  const reach = Math.ceil(sigma * 3);
  const weights = Array.from({ length: 2 * reach + 1 }, (_, at) => Math.exp(-((at - reach) ** 2) / 2 / sigma ** 2));
  const total = weights.reduce((sum, weight) => sum + weight);
  const pass = (from, to, step, along, across, stride) => {
    for (let line = 0; line < across; line++) {
      for (let at = 0; at < along; at++) {
        let sum = 0;
        for (let by = -reach; by <= reach; by++) sum += weights[by + reach] * from[line * stride + Math.min(along - 1, Math.max(0, at + by)) * step];
        to[line * stride + at * step] = sum / total;
      }
    }
  };
  const between = new Float32Array(width * height);
  const result = new Uint8ClampedArray(width * height);
  pass(data, between, 1, width, height, width);
  pass(between, result, width, height, width, 1);
  return { data: result, width, height };
}

/** `module` is the width of the thinnest line in pixels, `angle` in degrees; without a code only the table. */
function draw({ code, width = 1200, height = 900, module = 4, angle = 0, noise = 0, sigma = 0 }, seed) {
  const random = numbers(seed);
  const things = Array.from({ length: 26 }, () => [random() * width, random() * height, 20 + random() * width / 5, 10 + random() * height / 6, 60 + random() * 180]);
  const prints = Array.from({ length: 60 }, () => [random() * width, random() * height, 3 + random() * 4, 30 + random() * 160]);
  const data = new Float32Array(width * height);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) data[y * width + x] = 170 + 30 * Math.sin(x / 97) + 20 * Math.cos(y / 71);
  const fill = (left, top, wide, high, shade) => {
    for (let y = Math.ceil(top); y < Math.min(height, top + high); y++) {
      for (let x = Math.ceil(left); x < Math.min(width, left + wide); x++) {
        const value = shade(x - left, y - top);
        if (value !== null) data[y * width + x] = value;
      }
    }
  };
  for (const [left, top, wide, high, shade] of things) fill(left, top, wide, high, () => shade);
  for (const [left, top, size, wide] of prints) {
    fill(left, top, wide, size * 4, (x, y) => (Math.floor(x / size) % 2 && Math.floor(y / size) % 3 !== 1 ? 25 : null));
  }
  if (code) {
    const bits = modules(code);
    const half = bits.length / 2;
    const high = bits.length * 0.35;
    const [cos, sin] = [Math.cos(angle * Math.PI / 180), Math.sin(angle * Math.PI / 180)];
    const shade = (x, y, otherwise) => {
      const along = ((x - width / 2) * cos + (y - height / 2) * sin) / module;
      const across = (-(x - width / 2) * sin + (y - height / 2) * cos) / module;
      if (Math.abs(along) >= half + 10 || Math.abs(across) >= high + 4) return otherwise;
      return Math.abs(across) <= high && bits[Math.floor(along + half)] === '1' ? 30 : 225;
    };
    const far = Math.hypot(half + 14, high + 8) * module * 1.3;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (Math.hypot(x - width / 2, y - height / 2) > far) continue;
        const under = data[y * width + x];
        let sum = 0;
        for (let i = 0; i < 9; i++) sum += shade(x + (i % 3 + 0.5) / 3, y + (Math.floor(i / 3) + 0.5) / 3, under);
        data[y * width + x] = sum / 9;
      }
    }
  }
  let picture = { data: new Uint8ClampedArray(data), width, height };
  if (sigma) picture = blurred(picture, sigma);
  if (noise) {
    const normal = () => Math.sqrt(-2 * Math.log(random() + 1e-12)) * Math.cos(2 * Math.PI * random());
    for (let at = 0; at < picture.data.length; at++) picture.data[at] += normal() * noise;
  }
  return picture;
}

/** A PNG in shades of grey, as a file for a file chooser. */
function png({ data, width, height }) {
  const chunk = (type, content) => {
    const typed = Buffer.concat([Buffer.from(type), content]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(content.length);
    sum.writeUInt32BE(zlib.crc32(typed));
    return Buffer.concat([length, typed, sum]);
  };
  const rows = Buffer.alloc((width + 1) * height);
  for (let y = 0; y < height; y++) Buffer.from(data.buffer, data.byteOffset + y * width, width).copy(rows, y * (width + 1) + 1);
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  const signature = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const buffer = Buffer.concat([signature, chunk('IHDR', header), chunk('IDAT', zlib.deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
  return { name: 'photo.png', mimeType: 'image/png', buffer };
}

/** The module of a code that takes this share of the width of a photo. */
export const moduleOf = (share) => share * 1200 / 95;

const drawn = new Map();
const once = (key, make) => {
  if (!drawn.has(key)) drawn.set(key, make());
  return drawn.get(key);
};

/** A photo with the code, without one when it is null. */
export const codePhoto = (code, options = {}) => once(JSON.stringify([code, options]), () =>
  png(draw({ code, module: 5.6, angle: 6, sigma: 1, noise: 5, ...options }, 5)));

/** A photo with the code a bit askew and as wide as this share of the photo. */
export const slantedPhoto = (code, share, options = {}) => codePhoto(code, { module: moduleOf(share), angle: 3, ...options });

/** A photo with two codes beside each other, each {code, share}. */
export const twoCodesPhoto = (first, second) => once(JSON.stringify([first, second]), () => {
  const [a, b] = [first, second].map(({ code, share }, at) => draw({ code, module: moduleOf(share), angle: 3, sigma: 0.8, noise: 4 }, 5 + at));
  const { width, height } = a;
  const data = new Uint8ClampedArray(width * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) data[y * width + x] = x < width / 2 ? a.data[y * width + x + 300] : b.data[y * width + x - 300];
  }
  return png({ data, width, height });
});

/** A film for the made-up camera of Chromium. */
export function writeFilm(file, code) {
  const { data } = draw({ code, width: 640, height: 480, module: 3, angle: 3, sigma: 0.7, noise: 4 }, 6);
  const frame = Buffer.concat([Buffer.from('FRAME\n'), Buffer.from(data.buffer), Buffer.alloc(640 * 480 / 2, 128)]);
  fs.writeFileSync(file, Buffer.concat([Buffer.from('YUV4MPEG2 W640 H480 F10:1 Ip A1:1 C420jpeg\n'), frame, frame, frame]));
}
