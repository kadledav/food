// Own data as a file: through the share sheet of the phone, or as a download.

import * as api from '../api.js';
import { h } from '../dom.js';
import { field } from '../form.js';
import { addDays, now } from '../format.js';

const USUAL_DAYS = 90;

/** A phone app on the home screen cannot save a link, only share a file. */
const canShare = (file) => matchMedia('(pointer: coarse)').matches && Boolean(navigator.canShare?.({ files: [file] }));

function download(file) {
  const address = URL.createObjectURL(file);
  const link = h('a', { href: address, download: file.name, hidden: true });
  document.body.append(link);
  link.click();
  link.remove();
  // The browser reads it a moment after the click.
  setTimeout(() => URL.revokeObjectURL(address), 60_000);
}

/** Offers the file; false when the browser wants another tap first. */
async function handOver(file) {
  if (!canShare(file)) {
    download(file);
    return true;
  }
  try {
    await navigator.share({ files: [file] });
  } catch (problem) {
    if (problem.name === 'AbortError') return true;
    if (problem.name === 'NotAllowedError') return false;
    download(file);
  }
  return true;
}

export function exportForm() {
  const { date: today } = now();
  const from = h('input', { type: 'date', id: 'export-from', value: addDays(today, 1 - USUAL_DAYS), min: '2000-01-01', max: today });
  const to = h('input', { type: 'date', id: 'export-to', value: today, min: '2000-01-01', max: today });
  const said = h('p', { class: 'error', role: 'alert' });
  const ready = h('div', {});
  const give = async (format, button) => {
    said.textContent = '';
    ready.replaceChildren();
    if (!from.value || !to.value || from.value > to.value) {
      said.textContent = 'Zvol první a poslední den, první musí být dřív.';
      return;
    }
    button.setAttribute('aria-busy', 'true');
    try {
      const file = await api.exported(format, from.value, to.value);
      // It took so long that the phone no longer takes it for an answer to the tap.
      if (!await handOver(file)) ready.replaceChildren(h('button', { type: 'button', class: 'primary', onclick: async () => { await handOver(file); ready.replaceChildren(); } }, 'Soubor je připravený, uložit'));
    } catch (problem) {
      if (!(problem instanceof api.ApiError) || problem instanceof api.LoginNeeded) throw problem;
      said.textContent = problem.message;
    } finally {
      button.removeAttribute('aria-busy');
    }
  };
  const way = (format, label) => h('button', { type: 'button', onclick: (event) => give(format, event.target.closest('button')) }, label);
  return h('div', { class: 'part' },
    h('p', {}, 'Co je zapsané v jídelníčku, jako soubor. Tabulku otevře Excel i Numbers, JSON je pro jiné aplikace.'),
    h('div', { class: 'pair' }, field('Od', from), field('Do', to)),
    said, ready,
    h('div', { class: 'actions' }, way('csv', 'Tabulka (CSV)'), way('json', 'JSON')),
    h('p', { class: 'hint' }, 'V souborech nejsou fotky, dotazy, profil s cíli, vlastní potraviny ani zapamatované hodnoty. V tabulce chybí i\u00a0vlastní jídla, váha a\u00a0poznámky k\u00a0jídlům. Není to záloha.'),
    h('p', {}, h('a', { class: 'button', href: '#/pro-lekare' }, 'Zpráva pro lékaře')));
}
