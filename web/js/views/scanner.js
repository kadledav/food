// "Čárový kód": the camera looks for it by itself; without the camera there is
// a photo, or the digits under the bars.

import { ApiError } from '../api.js';
import { codeOf } from '../barcode.js';
import { pickPhoto } from '../capture.js';
import { fill, h, icon, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { now } from '../format.js';
import { startScan } from '../scans.js';
import { codeInImage, hasCamera, watchCamera } from '../scanning.js';

/** A photo was taken for the code, so there is time to look for it. */
const PATIENCE_MS = 3000;

async function codeInPhoto(file) {
  const address = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = address;
    await image.decode();
    return (await codeInImage(image, PATIENCE_MS))?.code ?? null;
  } catch {
    return null;
  } finally {
    URL.revokeObjectURL(address);
  }
}

/** For a meal of the day `date`. Resolves to {kind: 'scan', key}, or null. */
export async function scanCode(date) {
  let barcode = null;
  const closed = new AbortController();
  await sheet('Čárový kód', (close) => {
    const found = (code) => {
      barcode = code;
      close();
    };
    const said = h('p', { role: 'status' });
    const view = h('div', { class: 'scanner', hidden: true });
    const digits = h('input', { id: 'digits', inputmode: 'numeric', maxlength: 20, autocomplete: 'off', placeholder: 'třeba: 8590000000015' });
    const type = () => {
      const code = codeOf(digits.value);
      if (!code) {
        digits.focus();
        throw new ApiError('Tohle číslo nesedí. Zkontroluj, jestli je opsané celé.', 422);
      }
      found(code);
    };
    const photo = async () => {
      const file = await pickPhoto({ camera: true });
      said.textContent = 'Hledám kód…';
      const code = await codeInPhoto(file);
      if (closed.signal.aborted) return;
      if (code) found(code);
      else said.textContent = 'Kód se nepodařilo přečíst. Vyfoť ho víc zblízka a rovně, nebo opiš čísla pod ním.';
    };
    const watch = async () => {
      // Safari plays a video in the page only when it is muted and inline.
      const video = h('video', { muted: true, playsinline: true, autoplay: true, 'aria-label': 'Obraz z fotoaparátu' });
      video.muted = true;
      try {
        await watchCamera(video, found, closed.signal);
        if (closed.signal.aborted) return;
        fill(view, video, h('i', { 'aria-hidden': 'true' }));
        view.hidden = false;
        said.textContent = 'Namiř na čárový kód, přečte se sám.';
      } catch (problem) {
        said.textContent = problem?.name === 'NotAllowedError'
          ? 'Fotoaparát není povolený. Kód můžeš vyfotit, nebo opsat čísla pod ním.' : 'Živý obraz tu nejde. Kód můžeš vyfotit, nebo opsat čísla pod ním.';
      }
    };
    if (hasCamera()) watch();
    else said.textContent = 'Vyfoť kód zblízka, nebo opiš čísla pod ním.';
    return [
      view,
      said,
      // The picker may never answer, so the button does not wait for it.
      h('button', { type: 'button', onclick: () => { photo(); } }, icon('camera'), 'Vyfotit kód'),
      form({ button: 'Najít', onsubmit: type, quiet: true }, field('Čísla pod kódem', digits)),
      h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
    ];
  });
  closed.abort();
  if (barcode === null) return null;
  const { key } = await startScan({ barcode, moment: date === now().date ? now() : { date } });
  return { kind: 'scan', key };
}
