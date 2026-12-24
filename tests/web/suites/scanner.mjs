// The scanner with a made-up camera, in both browsers.

import assert from 'node:assert/strict';

import { codePhoto, twoCodesPhoto } from '../lib/barcode-pictures.mjs';
import { sleep, until, untilTrue } from '../lib/time.mjs';
import { BISCUITS, start, YOGURT } from '../lib/world.mjs';

/** A camera of the page that shows `window.__cam.img`; it is there only after localStorage.cam was set. */
function madeUpCamera() {
  // An empty page has no storage.
  if (location.protocol === 'about:') return;
  const camera = { mode: 'ok', calls: 0, tracks: [], img: null };
  window.__cam = camera;
  const getUserMedia = async () => {
    camera.calls++;
    if (camera.mode === 'refused') throw new DOMException('no', 'NotAllowedError');
    const canvas = Object.assign(document.createElement('canvas'), { width: 1280, height: 720 });
    const pen = canvas.getContext('2d');
    let count = 0;
    // Something has to change, or there are no new pictures.
    const drawing = setInterval(() => {
      pen.fillStyle = count++ % 2 ? '#777' : '#787878';
      pen.fillRect(0, 0, 1280, 720);
      if (camera.img) pen.drawImage(camera.img, 160, 0, 960, 720);
    }, 60);
    const stream = canvas.captureStream(15);
    for (const track of stream.getTracks()) {
      const stop = track.stop.bind(track);
      track.stop = () => {
        clearInterval(drawing);
        stop();
      };
      camera.tracks.push(track);
    }
    return stream;
  };
  const value = localStorage.cam ? { getUserMedia, enumerateDevices: async () => [] } : undefined;
  Object.defineProperty(navigator, 'mediaDevices', { configurable: true, value });
}

const { page, test, end, settled, go, fresh, button, link, text, setHidden, choosePhoto } = await start({
  prepare: (context) => context.addInitScript(madeUpCamera),
});

const openSheet = async () => {
  await go('/');
  await button('Jinak').click();
  await button('Čárový kód').click();
};

await test('two codes in the scanner: the person takes one', async () => {
  await openSheet();
  await choosePhoto(twoCodesPhoto({ code: YOGURT, share: 0.36 }, { code: BISCUITS, share: 0.3 }), 'Vyfotit kód');
  await button('8 590000 000015').click();
  await until(async () => assert.match(await text('.product h1'), /jogurt/));
  await link('Zpět').click();
});

/** What the video of the scanner is doing; `isLit` when it shows the made-up camera, which is never black. */
const videoState = () =>
  page.evaluate(() => {
    const video = document.querySelector('.scanner video');
    const pen = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d');
    if (video.videoWidth) pen.drawImage(video, 0, 0, 1, 1);
    const { paused, readyState, videoWidth, currentTime } = video;
    return { isLit: pen.getImageData(0, 0, 1, 1).data[0] > 0, paused, readyState, videoWidth, currentTime };
  });

/**
 * WebKit on Linux sometimes shows nothing of a stream that a canvas makes. The
 * page is opened again then, but only when the app has done its part: the video plays.
 */
const openCamera = async () => {
  await page.evaluate(() => {
    localStorage.cam = '1';
  });
  for (let turn = 1; ; turn++) {
    await fresh();
    await button('Jinak').click();
    await button('Čárový kód').click();
    await page.locator('.scanner video').waitFor();
    const isLit = await untilTrue(async () => (await videoState()).isLit, 4000).catch(() => false);
    if (isLit) return;
    const state = await videoState();
    console.log(`      the made-up camera shows nothing: ${JSON.stringify(state)}`);
    assert.equal(state.paused, false, 'the app plays the video');
    assert.ok(turn < 4, 'the made-up camera shows nothing again and again');
  }
};

const cameraCalls = () => page.evaluate(() => window.__cam.calls);

const sheet = () => text('dialog[open]');

const showTo = (f) =>
  page.evaluate(
    async (u) => {
      const i = new Image();
      await new Promise((r, j) => {
        i.onload = r;
        i.onerror = j;
        i.src = URL.createObjectURL(
          new Blob([Uint8Array.from(atob(u.split(',')[1]), (x) => x.charCodeAt(0))], { type: 'image/png' }),
        );
      });
      window.__cam.img = i;
    },
    'data:image/png;base64,' + f.buffer.toString('base64'),
  );

await test('a hard photo while the camera runs is read', async () => {
  await openCamera();
  // Too much for one glance of the camera, and still soon read by a slow machine.
  await choosePhoto(codePhoto(BISCUITS, { sigma: 1, module: 4, noise: 30 }), 'Vyfotit kód');
  await page.getByText('Hledám kód').waitFor();
  await until(async () => assert.match(await text('.product h1'), /Máslové/), 9000);
  await link('Zpět').click();
});

await test('two codes before the camera: said, none is taken', async () => {
  await openCamera();
  await showTo(twoCodesPhoto({ code: YOGURT, share: 0.36 }, { code: BISCUITS, share: 0.3 }));
  await until(async () => assert.match(await sheet(), /Vidím víc kódů/));
  await sleep(1500);
  assert.equal(await page.locator('.product').count(), 0);
  await showTo(codePhoto(YOGURT));
  await until(async () => assert.match(await text('.product h1'), /jogurt/));
  assert.equal(await page.evaluate(() => window.__cam.tracks.filter((x) => x.readyState === 'live').length), 0);
  await link('Zpět').click();
});

await test('hidden and back: not asked again; taken away: said, with a way on', async () => {
  await openCamera();
  assert.match(await sheet(), /20 cm/);
  await setHidden(true);
  assert.equal(await page.evaluate(() => window.__cam.tracks[0].readyState), 'ended');
  await setHidden(false);
  await settled();
  assert.equal(await cameraCalls(), 2);
  assert.equal(await page.evaluate(() => window.__cam.tracks[1].readyState), 'live');
  assert.match(await sheet(), /20 cm/);
  for (const v of [true, false, true, false, true]) await setHidden(v);
  await settled();
  assert.equal(await page.evaluate(() => window.__cam.tracks.filter((x) => x.readyState === 'live').length), 0, 'hidden again');
  await page.evaluate(() => {
    window.__cam.mode = 'refused';
  });
  await setHidden(false);
  await until(async () => assert.match(await sheet(), /přestal dávat obraz/));
  await button('Zkusit znovu').waitFor();
  await page.evaluate(() => {
    window.__cam.mode = 'ok';
  });
  await setHidden(true);
  await setHidden(false);
  await until(async () => assert.match(await sheet(), /20 cm/));
  assert.equal(await page.locator('.scanner').isVisible(), true);
  await page.evaluate(() => {
    for (const k of window.__cam.tracks) {
      k.stop();
      k.dispatchEvent(new Event('ended'));
    }
  });
  await until(async () => assert.match(await sheet(), /přestal dávat obraz/));
  assert.equal(await page.locator('.scanner').isVisible(), false);
  for (const n of ['Zkusit znovu', 'Vyfotit kód', 'Najít']) await button(n).waitFor();
  await page.evaluate(() => {
    window.__cam.mode = 'refused';
  });
  await button('Zkusit znovu').click();
  await until(async () => assert.match(await sheet(), /není povolený/));
  await page.evaluate(() => {
    window.__cam.mode = 'ok';
  });
  await button('Zkusit znovu').click();
  await until(async () => assert.match(await sheet(), /20 cm/));
  assert.equal(await page.locator('.scanner').isVisible(), true);
  await button('Zrušit').click();
});

await test('muted for long, then back', async () => {
  await openCamera();
  await page.evaluate(() => {
    const k = window.__cam.tracks[0];
    Object.defineProperty(k, 'muted', { configurable: true, get: () => window.__muted });
    window.__muted = true;
    k.dispatchEvent(new Event('mute'));
  });
  await settled();
  assert.match(await sheet(), /20 cm/);
  await until(async () => assert.match(await sheet(), /přestal dávat obraz/));
  await page.evaluate(() => {
    window.__muted = false;
    window.__cam.tracks[0].dispatchEvent(new Event('unmute'));
  });
  await until(async () => assert.match(await sheet(), /20 cm/));
  assert.equal(await cameraCalls(), 1);
  await button('Zrušit').click();
  await page.evaluate(() => {
    delete localStorage.cam;
  });
});

// How long it takes is in the log of the run: a slow phone has only the time of `PATIENCE_MS` in views/scanner.js.
for (const [name, options] of [
  ['an ordinary photo', {}],
  ['a blurred and noisy one', { sigma: 1.4, module: 4, noise: 20 }],
  ['one that is hard to read', { sigma: 1, module: 4, noise: 38 }],
]) {
  await test(`the reader alone, ${name}`, async () => {
    const { found, ms } = await page.evaluate(async (photo) => {
      const { greyOf, readBarcodes } = await import('/js/barcode.js');
      const bytes = Uint8Array.from(atob(photo), (letter) => letter.charCodeAt(0));
      const image = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
      const { width, height } = image;
      const pen = Object.assign(document.createElement('canvas'), { width, height }).getContext('2d');
      pen.drawImage(image, 0, 0);
      const data = greyOf(pen.getImageData(0, 0, width, height).data);
      const from = performance.now();
      const codes = readBarcodes({ data, width, height }, 20_000);
      return { found: codes.map(({ code }) => code), ms: Math.round(performance.now() - from) };
    }, codePhoto(BISCUITS, options).buffer.toString('base64'));
    console.log(`      read in ${ms} ms`);
    assert.deepEqual(found, [BISCUITS]);
  });
}

await end();
