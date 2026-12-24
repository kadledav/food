// "Čárový kód": the camera looks for it by itself; without the camera there is
// a photo, or the digits under the bars.

import { ApiError } from '../api.js';
import { codeOf } from '../barcode.js';
import { pickPhoto } from '../capture.js';
import { chooseCode } from '../choosing.js';
import { fill, h, icon, sheet } from '../dom.js';
import { field, form } from '../form.js';
import { now } from '../format.js';
import { startScan } from '../scans.js';
import { codesInImage, hasCamera, watchCamera } from '../scanning.js';

/** A photo was taken for the code, so there is time to look for it. */
const PATIENCE_MS = 3000;
/** From nearer many phones are not sharp. */
const AIM = 'Namiř na čárový kód asi z\u00a020\u00a0cm, přečte se sám.';

async function codesInPhoto(file) {
  const address = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = address;
    await image.decode();
    return await codesInImage(image, PATIENCE_MS);
  } catch {
    return [];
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
    /** What the camera does, and under its button what became of the photo. */
    const said = h('p', { role: 'status' });
    const photoSaid = h('p', { role: 'status', hidden: true });
    const retry = h('button', { type: 'button', hidden: true, onclick: () => { watch(); } }, 'Zkusit znovu');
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
      photoSaid.hidden = false;
      photoSaid.textContent = 'Hledám kód…';
      const codes = (await codesInPhoto(file)).map(({ code }) => code);
      if (closed.signal.aborted) return;
      const code = codes.length > 1 ? await chooseCode(codes) : codes[0];
      if (closed.signal.aborted) return;
      if (code) found(code);
      else photoSaid.textContent = codes.length > 1 ? 'Na fotce je víc kódů. Vyber jeden, nebo vyfoť jen jeden obal.' : 'Kód se nepodařilo přečíst. Vyfoť ho víc zblízka a rovně, nebo opiš čísla pod ním.';
    };
    let stopWatching = () => {};
    const watch = async () => {
      // Safari plays a video in the page only when it is muted and inline.
      const video = h('video', { muted: true, playsinline: true, autoplay: true, 'aria-label': 'Obraz z fotoaparátu' });
      video.muted = true;
      const ending = new AbortController();
      const end = () => ending.abort();
      closed.signal.addEventListener('abort', end, { signal: ending.signal });
      stopWatching();
      stopWatching = end;
      retry.hidden = true;
      const lost = (isLost) => {
        view.hidden = isLost;
        retry.hidden = !isLost;
        said.textContent = isLost ? 'Fotoaparát přestal dávat obraz, možná ho používá jiná aplikace. Zkus to znovu, vyfoť kód, nebo opiš čísla pod ním.' : AIM;
      };
      const several = () => { said.textContent = 'Vidím víc kódů. Namiř jen na jeden, třeba víc zblízka.'; };
      try {
        await watchCamera(video, { found, several, lost }, ending.signal);
        if (ending.signal.aborted) return;
        fill(view, video, h('i', { 'aria-hidden': 'true' }));
        view.hidden = !retry.hidden;
        if (retry.hidden) said.textContent = AIM;
      } catch (problem) {
        retry.hidden = false;
        said.textContent = problem?.name === 'NotAllowedError'
          ? 'Fotoaparát není povolený. Kód můžeš vyfotit, nebo opsat čísla pod ním.' : 'Živý obraz tu nejde. Kód můžeš vyfotit, nebo opsat čísla pod ním.';
      }
    };
    if (hasCamera()) watch();
    else said.textContent = 'Vyfoť kód zblízka, nebo opiš čísla pod ním.';
    return [
      view,
      said,
      retry,
      // The picker may never answer, so the button does not wait for it.
      h('button', { type: 'button', onclick: () => { photo(); } }, icon('camera'), 'Vyfotit kód'),
      photoSaid,
      form({ button: 'Najít', onsubmit: type, quiet: true }, field('Čísla pod kódem', digits)),
      h('button', { type: 'button', class: 'link', onclick: close }, 'Zrušit'),
    ];
  });
  closed.abort();
  if (barcode === null) return null;
  const { key } = await startScan({ barcode, moment: date === now().date ? now() : { date } });
  return { kind: 'scan', key };
}
