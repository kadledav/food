// Which suites there are, what they are about, and which of them a change needs.

/**
 * subjects   what the suite is about, for `CHANGES` below
 * seconds    how long it takes alone, to start the long ones first and to make even shards
 * browsers   when it makes sense only in some
 */
export const SUITES = {
  'above-the-keyboard': { subjects: ['layout', 'meals'], seconds: 30 },
  'capturing-meals': { subjects: ['meals'], seconds: 30 },
  'change-of-person': { subjects: ['people', 'questions'], seconds: 30 },
  'copies-to-other-days': { subjects: ['repeating'], seconds: 30 },
  'days-and-times': { subjects: ['days', 'meals'], seconds: 30 },
  'doctor-report': { subjects: ['overview'], seconds: 30 },
  'editing-meals': { subjects: ['meals', 'repeating'], seconds: 30 },
  'energy-proposal': { subjects: ['goal'], seconds: 30 },
  'export-and-accounts': { subjects: ['people'], seconds: 30 },
  'forms-with-lost-answers': { subjects: ['meals', 'goal', 'people', 'repeating'], seconds: 30 },
  'goal-and-energy': { subjects: ['goal', 'weight', 'overview'], seconds: 30 },
  'goal-bounds': { subjects: ['goal'], seconds: 30 },
  'large-text-and-focus': { subjects: ['layout'], seconds: 30 },
  'leaving-the-app': { subjects: ['meals', 'barcodes'], seconds: 30 },
  'live-camera': { subjects: ['barcodes'], seconds: 30, browsers: ['chromium'] },
  'meal-corrections': { subjects: ['corrections'], seconds: 30 },
  'new-version': { subjects: ['version'], seconds: 30 },
  'new-version-after-a-while': { subjects: ['version'], seconds: 30 },
  'new-version-while-picking': { subjects: ['version'], seconds: 30 },
  'overview-of-a-long-diary': { subjects: ['overview', 'goal'], seconds: 30 },
  'package-form': { subjects: ['barcodes'], seconds: 30 },
  'portions-with-lost-answers': { subjects: ['repeating'], seconds: 30 },
  'product-amounts': { subjects: ['barcodes'], seconds: 30 },
  'product-photos': { subjects: ['barcodes', 'meals'], seconds: 30 },
  'product-photos-undone': { subjects: ['barcodes', 'meals'], seconds: 30 },
  'products': { subjects: ['barcodes'], seconds: 30 },
  'products-changed-meanwhile': { subjects: ['barcodes'], seconds: 30 },
  'products-in-doubt': { subjects: ['barcodes'], seconds: 30 },
  'products-incomplete': { subjects: ['barcodes'], seconds: 30 },
  'products-switched-off': { subjects: ['barcodes'], seconds: 30 },
  'products-without-a-signal': { subjects: ['barcodes'], seconds: 30 },
  'questions': { subjects: ['questions'], seconds: 30 },
  'questions-and-the-day': { subjects: ['questions', 'days'], seconds: 30 },
  'questions-that-stall': { subjects: ['questions'], seconds: 30 },
  'questions-with-lost-answers': { subjects: ['questions'], seconds: 30 },
  'questions-without-a-signal': { subjects: ['questions'], seconds: 30 },
  'reflex-taps': { subjects: ['layout', 'barcodes'], seconds: 30 },
  'reflex-taps-on-other-screens': { subjects: ['layout', 'barcodes'], seconds: 30 },
  'refused-by-the-server': { subjects: ['meals', 'barcodes', 'questions'], seconds: 30 },
  'refused-copies': { subjects: ['meals', 'repeating'], seconds: 30 },
  'repeating-meals': { subjects: ['repeating'], seconds: 30 },
  'repeating-with-lost-answers': { subjects: ['repeating'], seconds: 30 },
  'scanner': { subjects: ['barcodes'], seconds: 30 },
  'suggestions': { subjects: ['suggestions'], seconds: 30 },
  'suggestions-on-today': { subjects: ['suggestions'], seconds: 30 },
  'sums-of-a-day': { subjects: ['days', 'overview'], seconds: 30 },
  'troubles': { subjects: ['troubles'], seconds: 30 },
  'troubles-patterns': { subjects: ['troubles', 'overview'], seconds: 30 },
  'typing-over-numbers': { subjects: ['meals', 'goal', 'weight', 'barcodes'], seconds: 30 },
  'verdicts-of-answers': { subjects: ['questions', 'suggestions'], seconds: 30 },
  'verdicts-of-products': { subjects: ['barcodes'], seconds: 30 },
  'weight': { subjects: ['weight'], seconds: 30 },
  'weight-after-a-long-delay': { subjects: ['weight'], seconds: 30 },
  'weight-without-a-signal': { subjects: ['weight'], seconds: 30 },
  'weight-questions': { subjects: ['weight'], seconds: 30 },
};

const EVERYTHING = null;

/**
 * Which subjects a changed file concerns; the first line that fits holds. A
 * file that no line knows needs everything, and so does all that every screen
 * uses: the day, the queue, the storage of the phone, the styles, the store.
 */
const CHANGES = [
  // Nothing that a browser could see.
  [/\.md$|^LICENSE$|^THIRD-PARTY-NOTICES\.txt$|^\.gitignore$|\.DS_Store$/, []],
  [/^(deploy|docs|tests\/api)\/|^tests\/server\.rs$|^src\/(.*\/)?tests\.rs$/, []],
  [/^tools\/(allowed-images\.txt|release\.py|dep-age\.py|licenses\.py|image-smoke\.py)$/, []],
  // The pages.
  [/^web\/js\/(barcode|barcode-worker|scanning|scans|looking)\.js$|^web\/js\/views\/(scanner|product|foods)\.js$/, ['barcodes']],
  [/^web\/js\/(questions)\.js$|^web\/js\/views\/(question|history)\.js$/, ['questions']],
  [/^web\/js\/(offering)\.js$|^web\/js\/views\/(suggesting)\.js$/, ['suggestions']],
  [/^web\/js\/(chart)\.js$|^web\/js\/views\/(overview|patterns|report|week)\.js$/, ['overview']],
  [/^web\/js\/(weight|weighing)\.js$/, ['weight', 'people']],
  [/^web\/js\/views\/(goal|need|diet)\.js$/, ['goal']],
  [/^web\/js\/troubles\.js$|^web\/js\/views\/feeling\.js$/, ['troubles', 'people']],
  [/^web\/js\/amending\.js$|^web\/js\/views\/(correcting|remembered)\.js$/, ['corrections', 'people']],
  [/^web\/js\/(copies|repeating|repertoire)\.js$|^web\/js\/views\/(again|reusing)\.js$/, ['repeating', 'meals']],
  [/^web\/js\/(capture|choosing|picture|taken)\.js$|^web\/js\/views\/capturing\.js$/, ['meals', 'barcodes', 'questions', 'layout']],
  [/^web\/js\/views\/editor\.js$|^web\/js\/(items|mending)\.js$/, ['meals', 'barcodes', 'repeating']],
  [/^web\/js\/views\/(account|accounts|settings|export)\.js$/, ['people', 'layout']],
  [/^web\/js\/version\.js$|^web\/sw\.js$/, ['version', 'repeating', 'questions']],
  [/^web\/js\/viewport\.js$/, ['layout']],
  // The server.
  [/^src\/(barcode|product|scan|lookup|open_food_facts)\.rs$|^src\/(http\/barcodes|store\/products)\.rs$|^tools\/fake-products\.py$/, ['barcodes']],
  [/^src\/suggestions\.rs$/, ['suggestions']],
  [/^src\/(patterns|chance|report|week|overview|summary|habits)\.rs$/, ['overview', 'troubles', 'suggestions']],
  [/^src\/(trend|need|target)\.rs$/, ['goal', 'weight', 'overview']],
  [/^src\/(trouble|http\/troubles|store\/troubles)\.rs$/, ['troubles', 'overview']],
  [/^src\/(password|throttle|auth|export|http\/accounts|store\/users)\.rs$/, ['people']],
  [/^src\/(http\/queries|store\/queries)\.rs$/, ['questions']],
  [/^src\/store\/corrections\.rs$/, ['corrections']],
  // The tests: a changed suite needs itself, see below; the rest of the folder everything.
];

/** The names of the suites that the changed files need. */
export function neededBy(files) {
  const needed = new Set();
  for (const file of files) {
    const suite = /^tests\/web\/suites\/(.*)\.mjs$/.exec(file)?.[1];
    if (suite) {
      if (suite in SUITES) needed.add(suite);
      continue;
    }
    const line = CHANGES.find(([pattern]) => pattern.test(file));
    const subjects = line ? line[1] : EVERYTHING;
    if (subjects === EVERYTHING) return { names: Object.keys(SUITES), because: file };
    for (const [name, suite] of Object.entries(SUITES)) if (suite.subjects.some((subject) => subjects.includes(subject))) needed.add(name);
  }
  return { names: Object.keys(SUITES).filter((name) => needed.has(name)), because: null };
}
