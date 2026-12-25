// The item of the fat that the person adds to a meal, as the server writes it.

const KCAL_IN_GRAM = 9;
/** As olive oil has. */
const SATURATED = 0.14;
const tenths = (value) => Math.round(value * 10) / 10;

/** `grams` are of a whole portion, the item is of `portion` ones. */
export function fatItem(grams, portion = 1) {
  const fat = tenths(grams * portion);
  return {
    name: 'tuk navíc', grams: fat, kcal: Math.round(grams * portion * KCAL_IN_GRAM), protein: 0, carbs: 0, fat, fat_high: fat, fiber: 0,
    saturated_fat: tenths(grams * portion * SATURATED), sugars: 0, salt: 0, added: true,
  };
}
