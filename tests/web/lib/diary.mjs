// Diaries of an invented person.

import { day } from './time.mjs';
import { item, newKey } from './world.mjs';

/** A usual day. */
export const MEALS = [
  { hue: 200, time: '07:40', meal: 'breakfast', title: 'Ovesná kaše s borůvkami', items: [item('ovesná kaše', 280, 310, 11, 49, 5, 6.5, 6), item('borůvky', 60, 34, 0.4, 8, 0.2, 0.3, 1.5)] },
  { time: '09:55', meal: 'morning_snack', title: 'Banán', items: [item('banán', 120, 107, 1.3, 27, 0.4, 0.4, 3)] },
  { hue: 90, time: '11:50', meal: 'lunch', title: 'Zeleninová polévka s nudlemi', items: [item('polévka', 300, 120, 5, 18, 2.5, 4, 3)] },
  { hue: 40, time: '12:05', meal: 'lunch', title: 'Kuřecí prsa s rýží a brokolicí', items: [item('kuřecí prsa', 150, 200, 42, 0, 3, 6, 0), item('rýže', 180, 235, 5, 50, 1, 2, 1), item('brokolice', 90, 30, 2.5, 4, 0.3, 0.5, 2.4)] },
  { hue: 10, time: '15:20', meal: 'afternoon_snack', title: 'Smažené hranolky s kečupem', flags: ['fried'], items: [item('hranolky', 120, 340, 4, 42, 16, 21, 4)] },
];

const whole = (name, kcal, fat) => [item(name, 300, kcal, 25, 60, fat * 0.8, fat)];

/**
 * 56 days: the weight stands still although the goal is to lose, one dinner
 * repeats before troubles. And what a real diary has and an invented one
 * easily lacks: meals without flags, without values, with a failed analysis.
 */
export async function addLongDiary({ api, addPhotoEntry, analysed, changeProfile }, { hasTroubles = true } = {}) {
  await changeProfile({ height_cm: 180, birth_year: 1985, sex: 'male', activity: 'light', goal: 'lose', pace: 0.25 });
  await api('PUT', `/weights/${day()}`, { kg: 85 });
  const add = (ago, time, meal, title, items, flags) =>
    api('POST', '/entries', { key: newKey(), date: day(-ago), time, meal, title, items, ...(flags !== undefined && { flags }) });
  const addTrouble = (id, more = {}) => hasTroubles && api('POST', `/entries/${id}/trouble`, more);
  for (let ago = 1; ago <= 56; ago++) {
    await add(ago, '12:00', 'lunch', 'Kuře s rýží', whole('kuře s rýží', 1100, 14), []);
    const isBad = ago % 6 === 3;
    const name = isBad ? 'Smažený sýr' : `Rizoto ${'abcdefghijklm'[ago % 13]}`;
    const dinner = await add(ago, '18:00', 'dinner', name, whole(name.toLowerCase(), 800, isBad ? 46 : 9), isBad ? ['fried'] : []);
    if (ago === 9) await api('POST', '/troubles', { key: newKey(), date: day(-ago), time: '23:30', strength: 1, note: '' });
    if (isBad && ago % 12 !== 3) await addTrouble(dinner.id, { strength: 2, hours: 2, note: ago === 9 ? 'tlak po jídle' : '' });
    if (isBad && ago % 12 === 3 && ago > 3) await addTrouble(dinner.id);
    if (ago % 3 === 0) await api('PUT', `/weights/${day(-ago)}`, { kg: ago % 2 ? 84.9 : 85.1 });
  }
  // Written by hand, nobody said what is in it; the fattest one of all.
  await add(4, '19:30', 'late_snack', 'Něco z oslavy', [item('něco z oslavy', 400, 900, 20, 40, 55, 60)], null);
  // Values unknown for good: an hour before a trouble, and alone on its day.
  const failed = await addPhotoEntry({ note: 'nesmysl', date: day(-4), time: '20:00', meal: 'late_snack' });
  const alone = await addPhotoEntry({ note: 'nesmysl', date: day(-62), time: '12:00', meal: 'lunch' });
  for (const { id } of [failed, alone]) await analysed(id);
  if (hasTroubles) {
    await api('POST', '/troubles', { key: newKey(), date: day(-4), time: '21:00', strength: null, note: '' });
    await addTrouble(failed.id, { key: newKey() });
  }
}

/** `MEALS` on each of the nine days before today, and the first three of them today with photos. */
export async function addUsualMeals({ api, addPhotoEntry }) {
  for (let ago = 1; ago <= 9; ago++) {
    for (const { time, meal, title, flags = [], items } of MEALS) await api('POST', '/entries', { key: newKey(), date: day(-ago), time, meal, title, flags, items });
  }
  for (const each of MEALS.slice(0, 3)) await addPhotoEntry(each);
}

/** A lunch of today with two items, shown on the screen. */
export async function openLunch({ addEntry, openEntry }) {
  const lunch = await addEntry(0, '12:10', 'lunch', 'Kuře s rýží', [item('kuře', 150, 200, 40, 0, 3.3, 6.1), item('rýže', 180, 235, 5, 50, 1, 2)], ['fried']);
  await openEntry(lunch.id);
  return lunch;
}
