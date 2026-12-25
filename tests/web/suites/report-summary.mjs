// The report begins with a summary and ends with the daily tables.

import assert from 'node:assert/strict';
import { day } from '../lib/time.mjs';
import { item, start } from '../lib/world.mjs';
import { addLongDiary } from '../lib/diary.mjs';

const w = await start({ analysisDelay: 0 });
const { page, test, end, go, fresh, reads, text, api } = w;
const heads = () => page.locator('.paper h3').allInnerTexts();

await test('a short diary', async () => {
  await w.addEntry(0, '08:00', 'breakfast', 'Kaše', [item('kaše', 300, 280, 10, 40, 5, 6)]);
  await api('PUT', `/weights/${day()}`, { kg: 85 });
  await go('/pro-lekare');
  await reads(/Souhrn/, '.paper');
  const x = await text('.paper');
  assert.match(x, / \| Jméno: \| /, 'a line to write it by hand');
  assert.match(x, /Potíže: v tomhle období žádné zapsané nejsou\. \| Tuk: průměr nejde říct, žádný den není zapsaný celý\. \| Váha: jediné vážení, 85 kg\. \| Zapsáno 1 ze 30 dnů, z toho celých 0\./);
  await w.wipe();
});

await test('days with a hole that are over the limit already are said too', async () => {
  const meal = (offset, time, kind, fat) => w.addEntry(offset, time, kind, 'Jídlo', [item('jídlo', 400, 900, 25, 60, fat)]);
  await meal(-4, '18:00', 'dinner', 80);
  await go('/pro-lekare');
  await reads(/Tuk: průměr nejde říct, žádný den není zapsaný celý\. Už podle zapsaného nad limitem 1 neúplný den\./, '.paper');
  for (const offset of [-1, -2, -3]) {
    await meal(offset, '12:00', 'lunch', 20);
    await meal(offset, '18:00', 'dinner', 20);
  }
  await go('/pro-lekare');
  await reads(/Tuk: průměr celých dnů 40 g, limit 50 g, nad limitem 0 ze 3 celých dnů a k tomu 1 neúplný den\./, '.paper');
  await w.wipe();
});

await test('summary, troubles, patterns, fattiest, tables last', async () => {
  await addLongDiary(w);
  await fresh();
  await go('/pro-lekare');
  await reads(/Souhrn/, '.paper');

  const all = await heads();
  assert.deepEqual(all.filter((one) => ['Souhrn', 'Potíže', 'Co se opakuje před potížemi', 'Jídla s nejvíc tuku', 'Tuk po dnech', 'Váha po dnech', 'Zápisy'].includes(one)), ['Souhrn', 'Potíže', 'Co se opakuje před potížemi', 'Jídla s nejvíc tuku', 'Tuk po dnech', 'Váha po dnech', 'Zápisy']);
});

await end();
