// Photos of meals, drawn by the browser: node itself has nothing that makes a JPEG.

const file = (buffer, name = 'photo.jpg', mimeType = 'image/jpeg') => ({ name, mimeType, buffer });

/** What a gallery can give instead of a photo. */
export const emptyPhoto = file(Buffer.alloc(0));
export const notPhoto = file(Buffer.from('Tohle není fotka.'));

export function drawPhotos(context) {
  const drawn = new Map();
  /** A plate in the given colour (0 to 360). */
  const photo = async ({ width = 900, height = 1200, hue = 30 } = {}) => {
    const key = [width, height, hue].join();
    if (!drawn.has(key)) {
      const page = await context.newPage();
      const data = await page.evaluate(([width, height, hue]) => {
        const canvas = Object.assign(document.createElement('canvas'), { width, height });
        const pen = canvas.getContext('2d');
        const circle = (x, y, radius, colour) => {
          pen.fillStyle = colour;
          pen.beginPath();
          pen.arc(x * width, y * height, radius * Math.min(width, height), 0, 7);
          pen.fill();
        };
        pen.fillStyle = `hsl(${hue + 180} 15% 45%)`;
        pen.fillRect(0, 0, width, height);
        circle(0.5, 0.5, 0.42, '#f4f1ea');
        for (let at = 0; at < 40; at++) circle(0.5 + 0.2 * Math.cos(at * 2.4), 0.5 + 0.16 * Math.sin(at * 3.7), 0.05, `hsl(${hue + at} 60% ${35 + at % 30}%)`);
        return canvas.toDataURL('image/jpeg', 0.85).split(',')[1];
      }, [width, height, hue]);
      await page.close();
      drawn.set(key, Buffer.from(data, 'base64'));
    }
    return file(drawn.get(key));
  };
  /** Another picture as a JPEG. */
  const asJpeg = async ({ mimeType, buffer }) => {
    const page = await context.newPage();
    const data = await page.evaluate(async (address) => {
      const image = new Image();
      image.src = address;
      await image.decode();
      const canvas = Object.assign(document.createElement('canvas'), { width: image.naturalWidth, height: image.naturalHeight });
      canvas.getContext('2d').drawImage(image, 0, 0);
      return canvas.toDataURL('image/jpeg', 0.9).split(',')[1];
    }, `data:${mimeType};base64,${buffer.toString('base64')}`);
    await page.close();
    return file(Buffer.from(data, 'base64'));
  };
  return { photo, asJpeg };
}

/** A photo cut off in the middle. */
export const damaged = ({ buffer }) => file(buffer.subarray(0, 300));

/** The JPEG with the time when it was taken, "2026-12-24 08:05:00", in its EXIF. */
export function takenAt({ buffer }, time) {
  const stamp = `${time.slice(0, 10).replaceAll('-', ':')}${time.slice(10)}\0`;
  const tiff = Buffer.alloc(64);
  tiff.write('MM');
  tiff.writeUInt16BE(42, 2);
  tiff.writeUInt32BE(8, 4);
  // The first directory only points to the one of EXIF, that one has DateTimeOriginal.
  tiff.writeUInt16BE(1, 8);
  tiff.writeUInt16BE(0x8769, 10);
  tiff.writeUInt16BE(4, 12);
  tiff.writeUInt32BE(1, 14);
  tiff.writeUInt32BE(26, 18);
  tiff.writeUInt16BE(1, 26);
  tiff.writeUInt16BE(0x9003, 28);
  tiff.writeUInt16BE(2, 30);
  tiff.writeUInt32BE(stamp.length, 32);
  tiff.writeUInt32BE(44, 36);
  tiff.write(stamp, 44, 'latin1');
  const exif = Buffer.concat([Buffer.from('Exif\0\0'), tiff]);
  const marker = Buffer.from([0xff, 0xe1, 0, 0]);
  marker.writeUInt16BE(exif.length + 2, 2);
  return file(Buffer.concat([buffer.subarray(0, 2), marker, exif, buffer.subarray(2)]));
}
