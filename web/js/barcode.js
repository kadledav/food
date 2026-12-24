// Reads the barcodes of food packages (EAN-13, EAN-8, UPC-A, UPC-E) from a
// grey picture. Pure computing: no page, no canvas, so it runs in a worker too.
//
// Straight lines are laid over the picture in many directions. The edges
// between dark and light along a line give widths of bars, and a code is only
// what fits as a whole: the guards at both ends and in the middle, the empty
// place around, every digit and the check digit. More lines have to agree.

/** Widths of the four stripes of a digit, in modules; seven together. */
const DIGITS = ['3211', '2221', '2122', '1411', '1132', '1231', '1114', '1312', '1213', '3112'].map((text) => [...text].map(Number));
const MIRRORED = DIGITS.map((widths) => [...widths].reverse());
/** Which digits of the left half are mirrored (1) tells the first digit of an EAN-13. */
const FIRST = ['000000', '001011', '001101', '001110', '010011', '011001', '011100', '010101', '010110', '011010'];
/** The same in a UPC-E tells its check digit, with 0 and 1 changed when the number begins with 1. */
const LAST = ['111000', '110100', '110010', '110001', '101100', '100110', '100011', '101010', '101001', '100101'];

/** The last digit that belongs to the ones before it. */
function checkDigit(digits) {
  let sum = 0;
  for (let index = 0; index < digits.length; index += 1) sum += digits[digits.length - 1 - index] * (index % 2 === 0 ? 3 : 1);
  return (10 - (sum % 10)) % 10;
}
const isWhole = (digits) => checkDigit(digits.slice(0, -1)) === digits.at(-1);

/** A short UPC-E as the UPC-A that it stands for. */
function lengthened([system, a, b, c, d, e, f, check]) {
  const middle = f <= 2 ? [a, b, f, 0, 0, 0, 0, c, d, e]
    : f === 3 ? [a, b, c, 0, 0, 0, 0, 0, d, e]
      : f === 4 ? [a, b, c, d, 0, 0, 0, 0, 0, e] : [a, b, c, d, e, 0, 0, 0, 0, f];
  return [system, ...middle, check];
}

/**
 * The code that typed digits mean, as text of 13 digits or of 8 for an EAN-8;
 * null when the length or the check digit is wrong. `isShort` when 8 digits are
 * known to be a UPC-E.
 */
export function codeOf(text, isShort = false) {
  const digits = [...text.replace(/[\s-]/g, '')].map(Number);
  if (digits.some((digit) => !Number.isInteger(digit))) return null;
  if (digits.length === 13 && isWhole(digits)) return digits.join('');
  if (digits.length === 12 && isWhole(digits)) return `0${digits.join('')}`;
  if (digits.length !== 8) return null;
  if (!isShort && isWhole(digits)) return digits.join('');
  const long = digits[0] <= 1 ? lengthened(digits) : null;
  return long && isWhole(long) ? `0${long.join('')}` : null;
}

/** Printed by the shop itself, with a weight or a price: it means nothing elsewhere. */
export const isOfShop = (code) => code.length === 13 && /^(2|02|04)/.test(code);

/**
 * How each kind is built: stripes from the first bar to the last one, modules,
 * where the digits stand, the guard in the middle and at the end. `sizes` are
 * the modules that a digit may seem to have and `off` how much its stripes may
 * be off together: a short code is easily mistaken, so it has to fit better.
 */
const KINDS = [
  { stripes: 59, modules: 95, digits: [3, 7, 11, 15, 19, 23, 32, 36, 40, 44, 48, 52], middle: 27, end: 3, left: 6, quiet: 4, sizes: [5, 9.4], off: 1.6, finish: ({ digits, mirrored }) => {
    const first = FIRST.indexOf(mirrored.slice(0, 6).join(''));
    const all = [first, ...digits];
    return first >= 0 && isWhole(all) ? all.join('') : null;
  } },
  { stripes: 43, modules: 67, digits: [3, 7, 11, 15, 24, 28, 32, 36], middle: 19, end: 3, left: 0, quiet: 5, sizes: [5.6, 8.6], off: 1.4, finish: ({ digits }) => (isWhole(digits) ? digits.join('') : null) },
  { stripes: 33, modules: 51, digits: [3, 7, 11, 15, 19, 23], middle: null, end: 6, left: 6, quiet: 6, sizes: [6, 8.1], off: 1, finish: ({ digits, mirrored }) => {
    const text = mirrored.join('');
    for (const system of [0, 1]) {
      const check = LAST.indexOf(system === 0 ? text : text.replace(/./g, (one) => String(1 - one)));
      const long = check >= 0 ? lengthened([system, ...digits, check]) : null;
      if (long && isWhole(long)) return `0${long.join('')}`;
    }
    return null;
  } },
];
/** So much worse has to be the second best digit. */
const LEAST_CLEAR = 0.25;

/** One kind of code that begins with the bar `at`: {code, kind, points}, how many it takes; or null. */
function decoded(widths, at, kind) {
  const { stripes, modules, digits: places, middle, end, left, quiet, sizes, off, finish } = kind;
  if (at < 1 || at + stripes >= widths.length) return null;
  let total = 0;
  for (let index = at; index < at + stripes; index += 1) total += widths[index];
  const module = total / modules;
  if (module < 0.8 || widths[at - 1] < quiet * module || widths[at + stripes] < quiet * module) return null;
  // The guards are of single modules. They also tell how much the ink has run.
  let dark = 0;
  let darks = 0;
  let light = 0;
  let lights = 0;
  const guard = (from, count) => {
    for (let index = from; index < from + count; index += 1) {
      const width = widths[index] / module;
      if (width < 0.25 || width > 2.4) return false;
      if ((index - at) % 2 === 0) { dark += width; darks += 1; } else { light += width; lights += 1; }
    }
    return true;
  };
  if (!guard(at, 3) || !guard(at + stripes - end, end) || (middle !== null && !guard(at + middle, 5))) return null;
  const run = Math.max(-0.6, Math.min(0.6, (dark / darks - light / lights) / 2));
  const digits = [];
  const mirrored = [];
  for (let place = 0; place < places.length; place += 1) {
    const from = at + places[place];
    const size = (widths[from] + widths[from + 1] + widths[from + 2] + widths[from + 3]) / module;
    if (size < sizes[0] || size > sizes[1]) return null;
    let best = Infinity;
    let second = Infinity;
    let digit = 0;
    let isMirrored = 0;
    for (let turned = 0; turned <= (place < left ? 1 : 0); turned += 1) {
      const patterns = turned ? MIRRORED : DIGITS;
      for (let one = 0; one < 10; one += 1) {
        let wrong = 0;
        for (let stripe = 0; stripe < 4; stripe += 1) {
          const bias = (from + stripe - at) % 2 === 0 ? -run : run;
          wrong += Math.abs(((widths[from + stripe] / module + bias) * 7) / size - patterns[one][stripe]);
        }
        if (wrong < best) {
          second = best;
          best = wrong;
          digit = one;
          isMirrored = turned;
        } else if (wrong < second) second = wrong;
      }
    }
    if (best > off || second - best < LEAST_CLEAR) return null;
    digits.push(digit);
    mirrored.push(isMirrored);
  }
  const code = finish({ digits, mirrored });
  return code && { code, kind, points: total };
}

/**
 * What stands on a line, given by its widths that begin with a light one; read
 * from both ends. `found` gets it with its `middle`, from the start of the line.
 */
function codesOn(widths, found) {
  if (widths.length < 35) return;
  for (const line of [widths, widths.length % 2 === 1 ? [...widths].reverse() : [...widths.slice(0, -1)].reverse()]) {
    const isTurned = line !== widths;
    const whole = isTurned ? line.reduce((sum, width) => sum + width, 0) : 0;
    let start = 0;
    for (let at = 1; at + 33 < line.length; at += 2) {
      start += line[at - 1] + (at > 1 ? line[at - 2] : 0);
      for (const kind of KINDS) {
        const one = decoded(line, at, kind);
        if (!one) continue;
        const middle = start + one.points / 2;
        found({ ...one, middle: isTurned ? whole - middle : middle });
      }
    }
  }
}

/**
 * Widths of the light and dark stripes along the brightness `values`, a light
 * one first. A change of less than `least` is noise.
 */
function stripes(values, length, least) {
  const places = [];
  let low = values[0];
  let high = values[0];
  let lowAt = 0;
  let highAt = 0;
  /** 1 when it goes up from a dark place, -1 when it goes down. */
  let way = 0;
  for (let index = 1; index < length; index += 1) {
    const value = values[index];
    if (value > high) { high = value; highAt = index; }
    if (value < low) { low = value; lowAt = index; }
    if (way >= 0 && high - value >= least) {
      places.push(highAt);
      way = -1;
      low = value;
      lowAt = index;
    } else if (way <= 0 && value - low >= least) {
      places.push(lowAt);
      way = 1;
      high = value;
      highAt = index;
    }
  }
  places.push(way >= 0 ? highAt : lowAt);
  if (places.length < 35) return [];
  // The edge is where the brightness is half way between both places.
  const widths = [];
  let last = 0;
  if (values[places[0]] < values[places[1]]) widths.push(0);
  for (let index = 0; index + 1 < places.length; index += 1) {
    const from = places[index];
    const to = places[index + 1];
    const half = (values[from] + values[to]) / 2;
    const falls = values[from] > values[to];
    let at = from + 1;
    while (at < to && (falls ? values[at] > half : values[at] < half)) at += 1;
    const before = values[at - 1];
    const edge = at - 1 + (before === values[at] ? 0 : (before - half) / (before - values[at]));
    widths.push(edge - last);
    last = edge;
  }
  widths.push(length - 1 - last);
  return widths;
}

// A blurred or a noisy code has no clear edges. There each digit is compared as
// a whole with how it would look when blurred as much.

/** Points for one module. */
const FINE = 4;
/** How much it may be blurred, in modules. */
const BLURS = [0.45, 0.7, 0.95, 1.2];
/** How well the guards and the digits of a line have to fit, 1 is the best. */
const LEAST_GUARDS = 0.8;
const LEAST_ALIKE = 0.955;
/** The worst digit of a line. */
const LEAST_DIGIT = 0.8;
/** Both halves have to meet in the middle, in modules. */
const MOST_APART = 1.6;
/** How much better than the second one each digit has to fit in all lines together, and on average. */
const LEAST_BETTER = 0.015;
const BETTER = 0.04;

/** Values of `bits` (1 is a bar) blurred by `blur`, with an average of 0 and the size of 1, without `aside` modules at both ends. */
function blurred(bits, aside, blur) {
  const values = [];
  for (let point = aside * FINE; point < (bits.length - aside) * FINE; point += 1) {
    const at = (point + 0.5) / FINE;
    let sum = 0;
    let all = 0;
    for (let index = 0; index < bits.length; index += 1) {
      const weight = Math.exp(-((index + 0.5 - at) ** 2) / (2 * (blur * blur + 1 / 12)));
      all += weight;
      if (bits[index] === '1') sum -= weight;
    }
    values.push(sum / all);
  }
  return evened(values);
}
function evened(values) {
  let middle = 0;
  for (const value of values) middle += value;
  middle /= values.length;
  let size = 0;
  for (let index = 0; index < values.length; index += 1) {
    values[index] -= middle;
    size += values[index] ** 2;
  }
  size = Math.sqrt(size) || 1;
  for (let index = 0; index < values.length; index += 1) values[index] /= size;
  return values;
}
const drawnBits = (widths, from) => widths.map((width, index) => String((index + from) % 2).repeat(width)).join('');
/** How everything looks for one blur. Before a digit on the left is always a bar and after it a space, on the right the other way. */
const looks = (blur) => ({
  left: [...DIGITS, ...MIRRORED].map((widths) => blurred(`01${drawnBits(widths, 0)}01`, 2, blur)),
  right: DIGITS.map((widths) => blurred(`10${drawnBits(widths, 1)}10`, 2, blur)),
  start: blurred('00000101', 1, blur),
  middle: blurred('1010101', 1, blur),
  end: blurred('10100000', 1, blur),
});
let LOOKS = null;

/** How much the part of the line that begins at `from` and has `module` points for a module looks like `look`. */
function alike(values, length, from, module, look, part) {
  const count = look.length;
  let middle = 0;
  for (let index = 0; index < count; index += 1) {
    const at = from + ((index + 0.5) / FINE) * module - 0.5;
    const left = Math.floor(at);
    if (left < 0 || left + 1 >= length) return -1;
    const value = values[left] + (values[left + 1] - values[left]) * (at - left);
    part[index] = value;
    middle += value;
  }
  middle /= count;
  let size = 0;
  let sum = 0;
  for (let index = 0; index < count; index += 1) {
    const value = part[index] - middle;
    size += value * value;
    sum += value * look[index];
  }
  return size > 0 ? sum / Math.sqrt(size) : -1;
}

const part = new Float32Array(16 * FINE);
/**
 * An EAN-13 between the points `from` and `to` of a line: `fits` is for each of
 * its 12 places how well every digit fits, `points` how many it takes, `middle`
 * where it has its middle. Null when there is none.
 */
function compared(values, length, from, to) {
  LOOKS ??= BLURS.map(looks);
  const rough = (to - from) / 95;
  let best = { alike: 0 };
  for (const look of LOOKS) {
    for (let before = -1.5; before <= 1.5; before += 0.25) {
      for (let after = -1.5; after <= 1.5; after += 0.25) {
        const first = from + before * rough;
        const module = (to + after * rough - first) / 95;
        const now = (alike(values, length, first - 4 * module, module, look.start, part)
          + alike(values, length, first + 93 * module, module, look.end, part)) / 2;
        if (now > best.alike) best = { alike: now, look, first, module };
      }
    }
  }
  if (best.alike < LEAST_GUARDS) return null;
  const { look, first, module } = best;
  const places = [];
  let sum = 0;
  let worst = 1;
  const drifts = [];
  // From both ends to the middle, each digit where the one before it leads: a
  // code on a bottle gets narrower at its sides.
  for (const [order, from, looksOf] of [[[0, 1, 2, 3, 4, 5], 3, look.left], [[11, 10, 9, 8, 7, 6], 8, look.right]]) {
    let drift = 0;
    for (const place of order) {
      const at = first + (from + 7 * place + drift) * module;
      let best = -1;
      let moved = 0;
      places[place] = looksOf.map((one) => {
        let most = -1;
        for (let aside = -0.45; aside <= 0.46; aside += 0.15) {
          const now = alike(values, length, at + aside * module, module, one, part);
          if (now > most) most = now;
          if (now > best) {
            best = now;
            moved = aside;
          }
        }
        return most;
      });
      drift += moved;
      sum += best;
      worst = Math.min(worst, best);
    }
    drifts.push(drift);
  }
  if (sum / 12 < LEAST_ALIKE || worst < LEAST_DIGIT || Math.abs(drifts[0] - drifts[1]) > MOST_APART) return null;
  const middle = first + (45 + (drifts[0] + drifts[1]) / 2) * module;
  return alike(values, length, middle, module, look.middle, part) < LEAST_GUARDS ? null : { fits: places, points: 95 * module, middle: first + 47.5 * module };
}

/** What more lines say together, `sums` of `lines` of them; null when it is not clear. */
function together(sums, lines) {
  const digits = [];
  const mirrored = [];
  let clear = 0;
  for (const fits of sums) {
    const [most, second] = [...fits].sort((a, b) => b - a);
    const least = (most - second) / lines;
    if (least < LEAST_BETTER) return null;
    clear += least;
    const which = fits.indexOf(most);
    digits.push(which % 10);
    mirrored.push(which >= 10 ? '1' : '0');
  }
  return clear / 12 < BETTER ? null : KINDS[0].finish({ digits, mirrored });
}

function calmed(values, length) {
  const calm = new Float32Array(length);
  for (let index = 0; index < length; index += 1) {
    const at = Math.max(2, Math.min(length - 3, index));
    calm[index] = (values[at - 2] + 2 * values[at - 1] + 3 * values[at] + 2 * values[at + 1] + values[at + 2]) / 9;
  }
  return calm;
}

/** Looks on a line for a busy part with empty places around it; `found` gets how the digits fit there. */
function busyParts(values, length, least, isNoisy, found) {
  const widths = stripes(isNoisy ? calmed(values, length) : values, length, least);
  const ends = [0];
  for (const width of widths) ends.push(ends.at(-1) + width);
  let turned = null;
  let tries = 0;
  for (let start = 0; start < widths.length; start += 2) {
    let widest = 0;
    for (let end = start + 2; end < widths.length && end < start + 90; end += 2) {
      const [from, to] = [ends[start + 1], ends[end]];
      const module = (to - from) / 95;
      widest = Math.max(widest, widths[end - 1], widths[end - 2] * (end > start + 2));
      // Nothing inside is wider than four modules, two may seem to be one.
      if (end < start + 20 || widest > 6.5 * module) continue;
      if (module < 0.9 || widths[start] < 5 * module || widths[end] < 5 * module) continue;
      tries += 1;
      if (tries > 6) return;
      const there = compared(values, length, from, to);
      if (there) found('there', there);
      turned ??= values.slice(0, length).reverse();
      const back = compared(turned, length, length - 1 - to, length - 1 - from);
      if (back) found('back', { ...back, middle: length - 1 - back.middle });
    }
  }
}

/** Directions of the lines in degrees, the usual ones first. */
const DIRECTIONS = [0, 90, 11, -11, 101, 79, 22, -22, 112, 68, 45, -45, 34, -34, 124, 56];
/** The brightness along a line, each value of more beside each other, `wide` on both sides. */
function sampled({ data, width, height }, x, y, dx, dy, values, wide) {
  let count = 0;
  for (; count < values.length; count += 1) {
    const px = x + dx * count;
    const py = y + dy * count;
    if (px < 1 || py < 1 || px >= width - 2 || py >= height - 2) break;
    let sum = 0;
    let points = 0;
    for (let beside = -wide; beside <= wide; beside += 1) {
      const qx = px - dy * beside;
      const qy = py + dx * beside;
      if (qx < 0 || qy < 0 || qx >= width - 1 || qy >= height - 1) continue;
      points += 1;
      const left = Math.floor(qx);
      const top = Math.floor(qy);
      const fx = qx - left;
      const fy = qy - top;
      const at = top * width + left;
      sum += (data[at] * (1 - fx) + data[at + 1] * fx) * (1 - fy) + (data[at + width] * (1 - fx) + data[at + width + 1] * fx) * fy;
    }
    values[count] = sum / points;
  }
  return count;
}

/** The part of a line that lies in the picture, as its first point; null when none does. */
function entering({ width, height }, x, y, dx, dy) {
  let from = -Infinity;
  let to = Infinity;
  for (const [place, step, most] of [[x, dx, width - 2.001], [y, dy, height - 2.001]]) {
    if (Math.abs(step) < 1e-9) {
      if (place < 1 || place > most) return null;
      continue;
    }
    const [one, other] = [(1 - place) / step, (most - place) / step];
    from = Math.max(from, Math.min(one, other));
    to = Math.min(to, Math.max(one, other));
  }
  return to - from > 60 ? [x + dx * (from + 0.001), y + dy * (from + 0.001)] : null;
}

/** Lines of one code may be this far from each other, of its length: along it, and across its bars. */
const ALONG = 0.3;
const ACROSS = 0.8;
/** Codes with their middles this near, of the length of the longer one, are one that was read in two ways. */
const SAME_PLACE = 0.35;
/** When there is one, others are looked for so many milliseconds more. */
const OTHERS_MS = 250;

/** Counts `one` {points, x, y} of another line to `sum` of those before. */
const counted = ({ lines, points, x, y }, one) => ({ lines: lines + 1, points: points + one.points, x: x + one.x, y: y + one.y });
const NOTHING = { lines: 0, points: 0, x: 0, y: 0 };
const isSamePlace = (one, other) => Math.hypot(one.x / one.lines - other.x / other.lines, one.y / one.lines - other.y / other.lines)
  < SAME_PLACE * Math.max(one.points / one.lines, other.points / other.lines);

/**
 * All codes in `picture` {data, width, height}, a byte of brightness for each
 * point: [{code, share}], the longest first. `share` is how long the code is,
 * from its first bar to the last one, of the width of the picture. Ends after
 * `patience` milliseconds.
 */
export function readBarcodes(picture, patience = 600) {
  const { width, height } = picture;
  let end = Date.now() + patience;
  const values = new Float32Array(Math.ceil(Math.hypot(width, height)) + 2);
  /**
   * Lays `count` lines in each direction. `reader` makes for each direction
   * {read, codes}: `read(length, place)` gets a line, `place(middle)` says where
   * in the picture a point of it is, and `codes()` what they say together.
   */
  const search = (count, wide, reader) => {
    let found = [];
    for (const degrees of DIRECTIONS) {
      const [dx, dy] = [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
      // Lines go beside each other from the middle, where the code usually is.
      const reach = Math.abs(width * dy) + Math.abs(height * dx);
      const { read, codes } = reader(dx, dy);
      for (let line = 0; line < count && Date.now() <= end; line += 1) {
        const aside = ((line % 2 === 0 ? 1 : -1) * Math.ceil(line / 2) * reach) / count;
        const from = entering(picture, width / 2 - dy * aside, height / 2 + dx * aside, dx, dy);
        const length = from ? sampled(picture, ...from, dx, dy, values, wide) : 0;
        if (length >= 60) read(length, (middle) => ({ x: from[0] + dx * middle, y: from[1] + dy * middle }));
      }
      if (found.length === 0) end = Math.min(end, Date.now() + (codes().length > 0 ? OTHERS_MS : Infinity));
      for (const one of codes()) {
        const rivals = found.filter((other) => other.code === one.code || isSamePlace(one, other));
        if (rivals.every(({ lines }) => lines < one.lines)) found = [...found.filter((other) => !rivals.includes(other)), one];
      }
      if (Date.now() > end) break;
    }
    return found.map(({ code, points, lines }) => ({ code, share: points / lines / width })).sort((a, b) => b.share - a.share);
  };
  const tries = [
    // Wide lines are calmer, but one that is not quite across blurs small bars.
    () => search(LINES, 1, () => byEdges(values)),
    ...[1, 4].map((wide) => () => search(LINES_BLURRED, wide, (dx, dy) => byLooks(values, wide > 1, dx, dy))),
  ];
  for (const look of tries) {
    const found = look();
    if (found.length > 0) return found;
  }
  return [];
}

/** Changes of brightness that count, of 255: the clear ones first. */
const CHANGES = [36, 16, 8];
const CHANGES_BLURRED = [24, 9];
/** So many lines go through the picture in one direction. */
const LINES = 90;
const LINES_BLURRED = 60;
/** So many lines have to agree on an EAN-13, EAN-8 and UPC-E: the shorter, the easier it is to be mistaken. */
const AGREEING = [3, 4, 5];
const AGREEING_BLURRED = 5;

/** Reads lines by their edges. */
function byEdges(values) {
  /** What the lines have read, by the code. */
  const votes = new Map();
  return {
    read: (length, place) => {
      const here = new Map();
      for (const change of CHANGES) {
        codesOn(stripes(values, length, change), (one) => here.set(one.code, one));
        if (here.size > 0) break;
      }
      for (const [code, { kind, points, middle }] of here) votes.set(code, { code, kind, ...counted(votes.get(code) ?? NOTHING, { points, ...place(middle) }) });
    },
    codes: () => {
      const all = [...votes.values()];
      return all.filter((one) => one.lines >= AGREEING[KINDS.indexOf(one.kind)]
        && all.every((other) => other === one || one.lines >= 3 * other.lines || !isSamePlace(one, other)));
    },
  };
}

/** Reads lines in the direction `dx`, `dy` by how the digits look, those of one code together. */
function byLooks(values, isNoisy, dx, dy) {
  /** {way, code, fits} and what `counted` sums, for each place with a code. */
  const places = [];
  const isOf = (sum, way, { points, x, y }) => {
    const [offX, offY] = [x - sum.x / sum.lines, y - sum.y / sum.lines];
    return sum.way === way && Math.abs(offX * dx + offY * dy) < ALONG * points && Math.abs(offY * dx - offX * dy) < ACROSS * points;
  };
  return {
    read: (length, place) => {
      for (const change of CHANGES_BLURRED) {
        busyParts(values, length, change, isNoisy, (way, { fits, points, middle }) => {
          const one = { points, ...place(middle) };
          let sum = places.find((each) => isOf(each, way, one));
          if (!sum) places.push(sum = { way, code: null, fits: fits.map((digits) => digits.map(() => 0)), ...NOTHING });
          if (sum.code) return;
          Object.assign(sum, counted(sum, one), { fits: sum.fits.map((digits, index) => digits.map((fit, digit) => fit + fits[index][digit])) });
          if (sum.lines >= AGREEING_BLURRED) sum.code = together(sum.fits, sum.lines);
        });
      }
    },
    codes: () => places.filter(({ code }) => code),
  };
}

/** The brightness of `points`, four bytes for each. */
export function greyOf(points) {
  const grey = new Uint8Array(points.length / 4);
  for (let index = 0, at = 0; index < grey.length; index += 1, at += 4) grey[index] = (points[at] * 77 + points[at + 1] * 151 + points[at + 2] * 28) >> 8;
  return grey;
}
