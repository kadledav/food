// The live camera of Chromium, which plays a film with a barcode. WebKit has no such camera.

import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

import { writeFilm } from '../lib/barcode-pictures.mjs';
import { until } from '../lib/time.mjs';
import { start, YOGURT } from '../lib/world.mjs';

const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'food-film-'));
process.on('exit', () => fs.rmSync(folder, { recursive: true, force: true }));
const film = path.join(folder, 'camera.y4m');
await writeFilm(film, YOGURT);

const { button, end, go, page, setHidden, test, text } = await start({
  launch: {
    args: ['--use-fake-ui-for-media-stream', '--use-fake-device-for-media-stream', `--use-file-for-fake-video-capture=${film}`],
  },
  phone: { permissions: ['camera'] },
  prepare: (context) =>
    context.addInitScript(() => {
      window.tracks = [];
      const { mediaDevices } = navigator;
      // An empty page has none.
      if (!mediaDevices) return;
      const open = mediaDevices.getUserMedia.bind(mediaDevices);
      mediaDevices.getUserMedia = async (wanted) => {
        const stream = await open(wanted);
        window.tracks.push(...stream.getTracks());
        return stream;
      };
      if (sessionStorage.withoutDetector) delete window.BarcodeDetector;
    }),
});
const openScanner = async () => {
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
};
const live = () => page.evaluate(() => window.tracks.filter(({ readyState }) => readyState === 'live').length);

await test('nothing asks for the camera before the sheet', async () => {
  assert.equal(await page.evaluate(() => window.tracks.length), 0);
});

for (const isOwn of [false, true]) {
  await test(`the camera reads the code by itself and is off then, with the ${isOwn ? 'own decoder' : 'decoder of the browser, if it has one'}`, async () => {
    if (isOwn)
      await page.evaluate(() => {
        sessionStorage.withoutDetector = '1';
      });
    await go('/');
    await page.reload();
    await page.locator('.left').waitFor();
    if (isOwn) assert.equal(await page.evaluate(() => typeof BarcodeDetector), 'undefined');
    await openScanner();
    await page.locator('.advice').waitFor({ timeout: 15_000 });
    assert.match(await text('.product h1'), /Bílý jogurt/);
    assert.equal(await page.evaluate(() => window.tracks.length), 1);
    assert.equal(await live(), 0);
  });
}

await test('closed: the camera is off; hidden: off, shown: on again', async () => {
  // A decoder that finds nothing, so that the scanner stays.
  await page.route('**/js/barcode-worker.js', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: 'onmessage = ({ data: { id } }) => postMessage({ id, found: [] })' }),
  );
  await page.reload();
  await page.locator('#screen > *').first().waitFor();
  await openScanner();
  await page.locator('.scanner video').waitFor();
  await until(async () => assert.equal(await live(), 1));
  await setHidden(true);
  await until(async () => assert.equal(await live(), 0));
  await setHidden(false);
  await until(async () => assert.equal(await live(), 1));
  await button('Zrušit').click();
  await until(async () => assert.equal(await live(), 0));
});

await end();
