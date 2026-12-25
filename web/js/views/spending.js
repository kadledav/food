// "Spotřeba AI": the own numbers, and what of them an administrator sees.

import * as api from '../api.js';
import { h } from '../dom.js';
import { outOf } from '../format.js';
import { presetName, presetWords } from '../models.js';
import { costWords, pastPart, priceHint, requestWords } from '../spending.js';

const line = (name, value, words) => h('div', {}, h('dt', {}, name), h('dd', {}, value, words && h('small', { class: 'under' }, words)));

export async function spending({ session }) {
  const { analyses } = session();
  const use = await api.usage();
  const [week, month] = [use.weeks[0], use.months[0]];
  return h('section', { class: 'settings' },
    h('h1', {}, 'Spotřeba AI'),
    h('section', {},
      h('dl', { class: 'targets' },
        line('Rozbory přes AI', presetName(use.preset), use.limit > 0 && presetWords(use.preset, analyses.thorough?.meal)),
        line('Dnes', use.limit === 0 ? 'vypnuto' : `${use.spent} ${outOf(use.limit)} ${use.limit === 1 ? 'rozboru' : 'rozborů'}`),
        line('Tento týden', costWords(week), requestWords(week)),
        line('Tento měsíc', costWords(month), requestWords(month))),
      use.limit === 0 && h('p', {}, 'Rozbory přes AI má tvůj účet vypnuté, zapnout je může správce.'),
      use.limit > 0 && !analyses.available && h('p', {}, 'Rozbory teď nejsou na serveru zapnuté.')),
    h('section', {}, pastPart(use), priceHint(use.since)),
    h('p', { class: 'hint' }, 'Správci se ukazují jen tahle čísla a\u00a0poslední den, kdy se účet použil, ne co jíš nebo vážíš. Může ale účtu nastavit nové přihlášení, a\u00a0tak se do něj dostat.'),
    h('nav', { class: 'bar', 'aria-label': 'Zpět' }, h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět')));
}
