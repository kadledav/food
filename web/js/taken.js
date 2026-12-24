// When a photo was taken, as the camera wrote it into the JPEG. Read in the
// phone before the picture is made small, which leaves such data out.

/** The metadata stand at the beginning. */
const HEAD_BYTES = 256 * 1024;
const EXIF = 0x8769;
const TAKEN = 0x9003;

/** Resolves to {date, time} by the clock of the camera, or null. */
export async function takenAt(file) {
  try {
    const view = new DataView(await file.slice(0, HEAD_BYTES).arrayBuffer());
    const start = exifStart(view);
    return start === null ? null : read(view, start);
  } catch {
    // Not a JPEG, or metadata that do not make sense.
    return null;
  }
}

/** Where the TIFF block of the metadata begins. */
function exifStart(view) {
  if (view.getUint16(0) !== 0xffd8) return null;
  for (let at = 2; view.getUint8(at) === 0xff && view.getUint8(at + 1) !== 0xda; at += 2 + view.getUint16(at + 2)) {
    // "Exif"
    if (view.getUint8(at + 1) === 0xe1 && view.getUint32(at + 4) === 0x45786966) return at + 10;
  }
  return null;
}

function read(view, start) {
  const little = view.getUint16(start) === 0x4949;
  /** Where the value, or its address, of a tag stands in the directory at `at`. */
  const find = (at, tag) => {
    const count = view.getUint16(at, little);
    for (let index = 0; index < count; index += 1) {
      const place = at + 2 + index * 12;
      if (view.getUint16(place, little) === tag) return place + 8;
    }
    return null;
  };
  const follow = (place) => start + view.getUint32(place, little);
  const directory = find(follow(start + 4), EXIF);
  const place = directory && find(follow(directory), TAKEN);
  if (!place) return null;
  const text = String.fromCharCode(...new Uint8Array(view.buffer, follow(place), 16));
  const [, year, month, day, time] = /^(\d{4}):(\d\d):(\d\d) (\d\d:\d\d)$/.exec(text) ?? [];
  return time && Number(year) >= 2000 ? { date: `${year}-${month}-${day}`, time } : null;
}
