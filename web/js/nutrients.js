// The values of food: those that are always known and counted with, and the
// details of a label that nobody may know. Unknown is null and never zero; a
// sum in which some are missing has their names in `at_least`. Everything here
// is pure.

export const COUNTED = ['kcal', 'protein', 'carbs', 'fat', 'fat_high', 'fiber'];
export const DETAILS = ['saturated_fat', 'sugars', 'salt'];

/** Labels round what is in 100 g so much that a part may be over its whole: as in src/details.rs, change both or none. */
const ROUNDING = 0.5;

/** The details of `food`, null for those that are not known to the end. */
export const detailsOf = (food) => Object.fromEntries(DETAILS.map((name) => [name, food.at_least?.includes(name) ? null : food[name] ?? null]));

/** Only the values of `food`. */
export const nutrientsOf = (food) => ({ ...Object.fromEntries(COUNTED.map((name) => [name, food[name]])), ...detailsOf(food) });

/** `food` that weighs `grams`, without the details that it cannot have: nobody is asked to put those right. */
export function possible(food, grams) {
  const rounding = ROUNDING * Math.max(1, grams / 100);
  const most = { saturated_fat: Math.min(food.fat, grams), sugars: Math.min(food.carbs, grams), salt: grams };
  const details = Object.entries(detailsOf(food)).map(([name, value]) => [name, value !== null && value >= 0 && value <= most[name] + rounding ? value : null]);
  return { ...food, ...Object.fromEntries(details) };
}

/** Sums of tenths are not exact tenths: as the server rounds them, salt more finely. */
const PARTS = { kcal: 1, salt: 100 };
const rounded = (name, value) => Math.round(value * (PARTS[name] ?? 10)) / (PARTS[name] ?? 10);

/** `food` as the server keeps it. */
export const asKept = (food) => ({
  ...food, grams: rounded('grams', food.grams),
  ...Object.fromEntries([...COUNTED, ...DETAILS].filter((name) => food[name] != null).map((name) => [name, rounded(name, food[name])])),
});

/** Between which numbers what is rounded may lie. */
const around = (name, value) => { const half = 0.5 / (PARTS[name] ?? 10) + 1e-9; return [value - half, value + half]; };
/** Can `one` and `other`, two weights as the server keeps them, be of a food with the same values? */
export const isAsRich = (one, other) => [...COUNTED, ...DETAILS].every((name) => {
  if (one[name] == null || other[name] == null) return (one[name] ?? null) === (other[name] ?? null);
  const [[least, most], [otherLeast, otherMost]] = [one, other].map((food) => {
    const [[low, high], [light, heavy]] = [around(name, food[name]), around('grams', food.grams)];
    return [low / heavy, light > 0 ? high / light : Infinity];
  });
  return least <= otherMost && otherLeast <= most;
});

/** All of `foods` together. "At least nothing" says nothing, so that is unknown too. */
export function sumOf(foods) {
  const sums = [...COUNTED, ...DETAILS].map((name) => ({
    name,
    value: rounded(name, foods.reduce((sum, food) => sum + (food[name] ?? 0), 0)),
    isWhole: foods.every((food) => food[name] != null && !food.at_least?.includes(name)),
  }));
  return {
    ...Object.fromEntries(sums.map(({ name, value, isWhole }) => [name, isWhole || value > 0 ? value : null])),
    at_least: sums.filter(({ value, isWhole }) => !isWhole && value > 0).map(({ name }) => name),
  };
}
