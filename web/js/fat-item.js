// The item of the fat that the person adds to a meal, as the server writes it.

const KCAL_IN_GRAM = 9;
const tenths = (value) => Math.round(value * 10) / 10;

/** `grams` are of a whole portion, the item is of `portion` ones. */
export function fatItem(grams, portion = 1) {
  const fat = tenths(grams * portion);
  return { name: 'tuk z přípravy', grams: fat, kcal: Math.round(grams * portion * KCAL_IN_GRAM), protein: 0, carbs: 0, fat, fat_high: fat, fiber: 0, added: true };
}
