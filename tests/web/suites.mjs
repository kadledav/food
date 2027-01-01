// Which suites there are, what they are about, and which of them a change needs.

/**
 * subjects   what the suite is about, for `CHANGES` below
 * seconds    how long it takes alone, to start the long ones first and to make even shards
 * browsers   when it makes sense only in some
 */
export const SUITES = {
  'above-the-keyboard': { subjects: ['layout', 'meals'], seconds: 16 },
  'added-fat': { subjects: ['added-fat', 'meals', 'corrections'], seconds: 30 },
  'basic-foods': { subjects: ['meals', 'repeating', 'recipes'], seconds: 20 },
  'capturing-meals': { subjects: ['meals'], seconds: 64 },
  'change-of-person': { subjects: ['people', 'questions'], seconds: 41 },
  'copies-to-other-days': { subjects: ['repeating'], seconds: 50 },
  'days-and-times': { subjects: ['days', 'meals'], seconds: 12 },
  'doctor-report': { subjects: ['overview'], seconds: 5 },
  'editing-meals': { subjects: ['meals', 'repeating'], seconds: 16 },
  'energy-proposal': { subjects: ['goal'], seconds: 4 },
  'export-and-accounts': { subjects: ['people'], seconds: 6 },
  'fiber-and-regular-meals': { subjects: ['overview', 'suggestions'], seconds: 4 },
  'forms-with-lost-answers': { subjects: ['meals', 'goal', 'people', 'repeating'], seconds: 12 },
  'goal-and-energy': { subjects: ['goal', 'weight', 'overview'], seconds: 12 },
  'goal-bounds': { subjects: ['goal'], seconds: 7 },
  'google': { subjects: ['people'], seconds: 24 },
  'keeping-the-weight': { subjects: ['goal', 'weight', 'overview'], seconds: 15 },
  'large-text-and-focus': { subjects: ['layout'], seconds: 4 },
  'leaving-the-app': { subjects: ['meals', 'barcodes'], seconds: 31 },
  'live-camera': { subjects: ['barcodes'], seconds: 5, browsers: ['chromium'] },
  'meal-corrections': { subjects: ['corrections'], seconds: 33 },
  'more-photos': { subjects: ['meals'], seconds: 44 },
  'more-photos-over-the-limit': { subjects: ['meals'], seconds: 8 },
  'new-version': { subjects: ['version'], seconds: 42 },
  'new-version-after-a-while': { subjects: ['version'], seconds: 21 },
  'new-version-while-picking': { subjects: ['version'], seconds: 41 },
  'only-google': { subjects: ['people'], seconds: 11 },
  'overview-of-a-long-diary': { subjects: ['overview', 'goal'], seconds: 12 },
  'package-form': { subjects: ['barcodes'], seconds: 14 },
  'packages-without-a-signal': { subjects: ['barcodes'], seconds: 30 },
  'portions-with-lost-answers': { subjects: ['repeating'], seconds: 13 },
  'product-amounts': { subjects: ['barcodes'], seconds: 42 },
  'product-photos': { subjects: ['barcodes', 'meals'], seconds: 33 },
  'product-photos-undone': { subjects: ['barcodes', 'meals'], seconds: 20 },
  'products': { subjects: ['barcodes'], seconds: 15 },
  'products-changed-meanwhile': { subjects: ['barcodes'], seconds: 11 },
  'products-in-doubt': { subjects: ['barcodes'], seconds: 13 },
  'products-incomplete': { subjects: ['barcodes'], seconds: 12 },
  'products-by-name': { subjects: ['barcodes', 'repeating', 'meals'], seconds: 25 },
  'products-into-a-meal': { subjects: ['barcodes', 'meals'], seconds: 12 },
  'flags-of-other-food': { subjects: ['meals', 'repeating', 'recipes'], seconds: 10 },
  'products-found-and-waiting': { subjects: ['barcodes', 'repeating'], seconds: 10 },
  'products-switched-off': { subjects: ['barcodes'], seconds: 3 },
  'products-without-a-signal': { subjects: ['barcodes'], seconds: 30 },
  'quarter-by-weeks': { subjects: ['overview'], seconds: 15 },
  'questions': { subjects: ['questions'], seconds: 40 },
  'questions-and-the-day': { subjects: ['questions', 'days'], seconds: 62 },
  'questions-that-stall': { subjects: ['questions'], seconds: 60 },
  'questions-with-lost-answers': { subjects: ['questions'], seconds: 69 },
  'questions-without-a-signal': { subjects: ['questions'], seconds: 31 },
  'spending': { subjects: ['people', 'layout', 'meals'], seconds: 8 },
  'recipes': { subjects: ['recipes', 'repeating'], seconds: 25 },
  'recipes-on-a-bad-network': { subjects: ['recipes', 'repeating', 'suggestions'], seconds: 30 },
  'reflex-taps': { subjects: ['layout', 'barcodes'], seconds: 10 },
  'reflex-taps-at-every-step': { subjects: ['layout', 'barcodes'], seconds: 57 },
  'reflex-taps-on-large-codes': { subjects: ['layout', 'barcodes'], seconds: 45 },
  'reflex-taps-on-small-codes': { subjects: ['layout', 'barcodes'], seconds: 70 },
  'reflex-taps-on-other-screens': { subjects: ['layout', 'barcodes'], seconds: 39 },
  'refused-by-the-server': { subjects: ['meals', 'barcodes', 'questions'], seconds: 17 },
  'refused-copies': { subjects: ['meals', 'repeating'], seconds: 6 },
  'repeating-meals': { subjects: ['repeating'], seconds: 19 },
  'repeating-with-lost-answers': { subjects: ['repeating'], seconds: 96 },
  'scanner': { subjects: ['barcodes'], seconds: 14 },
  'shortcut-keys': { subjects: ['shortcuts', 'people'], seconds: 15 },
  'reading-keys': { subjects: ['shortcuts', 'people'], seconds: 12 },
  'suggestions': { subjects: ['suggestions'], seconds: 19 },
  'suggestions-on-today': { subjects: ['suggestions'], seconds: 6 },
  'second-step': { subjects: ['people'], seconds: 30 },
  'sums-of-a-day': { subjects: ['days', 'overview'], seconds: 9 },
  'tables-of-packages': { subjects: ['barcodes'], seconds: 30 },
  'troubles': { subjects: ['troubles'], seconds: 31 },
  'troubles-patterns': { subjects: ['troubles', 'overview'], seconds: 2 },
  'typing-over-numbers': { subjects: ['meals', 'goal', 'weight', 'barcodes'], seconds: 32 },
  'unfinished-days': { subjects: ['overview'], seconds: 10 },
  'variety': { subjects: ['overview'], seconds: 10 },
  'usual-meal': { subjects: ['suggestions', 'repeating'], seconds: 30 },
  'verdicts-of-answers': { subjects: ['questions', 'suggestions'], seconds: 29 },
  'verdicts-of-products': { subjects: ['barcodes'], seconds: 62 },
  'verdicts-without-refused-meals': { subjects: ['days', 'meals', 'barcodes', 'questions', 'repeating', 'suggestions'], seconds: 40 },
  'values-of-the-day': { subjects: ['days', 'meals', 'goal', 'layout'], seconds: 12 },
  'waist': { subjects: ['weight', 'overview'], seconds: 30 },
  'weight': { subjects: ['weight'], seconds: 32 },
  'weight-after-a-long-delay': { subjects: ['weight'], seconds: 29 },
  'weight-without-a-signal': { subjects: ['weight'], seconds: 10 },
  'weight-questions': { subjects: ['weight'], seconds: 19 },
  'help': { subjects: ['help', 'layout'], seconds: 25 },
  // No browser is needed for it, so once is enough.
  'help-names': { subjects: ['help'], seconds: 1, browsers: ['chromium'] },
  'judged-by-itself': { subjects: ['days', 'meals'], seconds: 6 },
  'when-nothing-is-left': { subjects: ['questions'], seconds: 20 },
  'notes-for-known-meals': { subjects: ['meals', 'corrections'], seconds: 30 },
  'photos-written-at-once': { subjects: ['meals', 'corrections'], seconds: 40 },
  'what-fits-now': { subjects: ['days'], seconds: 16 },
  'when-to-call': { subjects: ['troubles', 'days'], seconds: 32 },
  'troubles-after-a-meal': { subjects: ['troubles'], seconds: 12 },
  'the-other-ways': { subjects: ['meals', 'repeating', 'layout'], seconds: 8 },
  'averages-and-values': { subjects: ['overview', 'layout'], seconds: 12 },
  'another-amount': { subjects: ['amounts', 'meals', 'corrections', 'added-fat'], seconds: 90 },
  'averages-first': { subjects: ['overview'], seconds: 4 },
  'one-way-of-fat': { subjects: ['days', 'overview'], seconds: 3 },
  'correcting-in-one-sheet': { subjects: ['corrections', 'meals'], seconds: 8 },
  'deleted-with-a-way-back': { subjects: ['meals', 'days'], seconds: 60 },
  'found-in-the-year': { subjects: ['repeating'], seconds: 5 },
  'looking-in-own-foods': { subjects: ['meals', 'corrections'], seconds: 5 },
  'report-summary': { subjects: ['overview'], seconds: 3 },
  'not-starting': { subjects: ['starting', 'version'], seconds: 145 },
  'not-starting-from-the-phone': { subjects: ['starting', 'version'], seconds: 10 },
  'nutrition-table': { subjects: ['meals', 'days', 'added-fat', 'repeating', 'layout'], seconds: 25 },
  'writing-by-hand': { subjects: ['meals', 'days'], seconds: 15 },
  'old-addresses': { subjects: ['version', 'people'], seconds: 36 },
  'taps-while-something-comes': { subjects: ['layout', 'meals', 'days', 'questions', 'corrections'], seconds: 40 },
  'changed-under-the-finger': { subjects: ['meals', 'days', 'questions', 'corrections', 'amounts', 'recipes', 'repeating'], seconds: 125 },
  'own-taps-in-a-row': { subjects: ['meals', 'corrections', 'amounts', 'added-fat', 'repeating'], seconds: 130 },
  'meal-in-its-day': { subjects: ['days', 'meals', 'amounts', 'added-fat', 'goal', 'layout'], seconds: 15 },
  'small-things': { subjects: ['layout', 'meals', 'days'], seconds: 7 },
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
  [/^(deploy|docs|tests\/api|tests\/fixtures)\/|^tests\/server\.rs$|^src\/(.*\/)?tests\.rs$/, []],
  [/^tools\/(allowed-images\.txt|release\.py|dep-age\.py|licenses\.py|image-smoke\.py|try-shortcut\.py|download-diary\.py)$/, []],
  [/^tools\/basic-foods\/|^tests\/basic_foods\.rs$/, []],
  // The pages.
  [/^web\/js\/(barcode|barcode-worker|scanning|scans|looking|packages|tables|keeping)\.js$|^web\/js\/views\/(scanner|product|package|checking)\.js$/, ['barcodes']],
  [/^web\/js\/(views\/)?products\.js$/, ['barcodes', 'repeating', 'meals']],
  [/^web\/js\/fitting\.js$/, ['barcodes', 'recipes', 'repeating', 'meals']],
  [/^web\/js\/views\/over-limit\.js$/, ['meals']],
  [/^web\/js\/views\/instead\.js$/, ['barcodes', 'meals']],
  [/^web\/js\/views\/foods\.js$/, ['barcodes', 'meals', 'corrections']],
  [/^web\/js\/questions\.js$|^web\/js\/views\/(question|history)\.js$/, ['questions']],
  [/^web\/js\/offering\.js$|^web\/js\/views\/(suggesting|usual)\.js$/, ['suggestions']],
  [/^web\/js\/chart\.js$|^web\/js\/views\/(averages|measures|overview|patterns|period-words|quarter|report|variety|week)\.js$/, ['overview']],
  [/^web\/js\/(weight|weighing|waist|dated|asking)\.js$|^web\/js\/views\/(waist|keeping)\.js$/, ['weight', 'goal', 'overview', 'people']],
  [/^web\/js\/views\/(goal|need|diet)\.js$/, ['goal', 'overview', 'meals']],
  [/^web\/js\/troubles\.js$|^web\/js\/views\/feeling\.js$/, ['troubles', 'days', 'overview', 'people']],
  [/^web\/js\/views\/calling\.js$/, ['troubles', 'days']],
  [/^src\/(variety\.rs|food_groups\.(rs|txt))$/, ['overview']],
  [/^web\/js\/views\/nourishment\.js$|^src\/(nourishment|store\/fiber)\.rs$/, ['overview', 'suggestions']],
  [/^web\/js\/amending\.js$|^web\/js\/views\/noting\.js$/, ['corrections', 'meals', 'people']],
  [/^web\/js\/views\/(correcting|remembered)\.js$/, ['corrections', 'people']],
  [/^web\/js\/(basic-foods|basic-foods-list|words)\.js$/, ['meals', 'repeating', 'recipes']],
  [/^web\/js\/(copies|repeating|repertoire)\.js$|^web\/js\/views\/(again|reusing)\.js$/, ['repeating', 'meals', 'questions', 'suggestions']],
  [/^web\/js\/(batch|capture|choosing|picture|taken)\.js$|^web\/js\/views\/(capturing|photos)\.js$/, ['meals', 'barcodes', 'questions', 'layout']],
  [/^web\/js\/(recipes|pot|unknowns)\.js$|^web\/js\/views\/(recipe|helping)\.js$/, ['recipes', 'meals', 'repeating']],
  [/^web\/js\/views\/editor\.js$|^web\/js\/(items|mending)\.js$/, ['meals', 'barcodes', 'repeating', 'recipes']],
  [/^web\/js\/views\/(account|accounts|account-use|spending|settings|export|second-step|google)\.js$|^web\/js\/(one-time|proof|google|spending|models)\.js$/, ['people', 'layout', 'meals', 'goal']],
  [/^web\/js\/nutrition-table\.js$/, ['meals', 'days', 'questions', 'layout']],
  [/^web\/js\/views\/day-values\.js$/, ['meals', 'days', 'added-fat', 'goal', 'layout']],
  [/^web\/js\/(added-fat|fat-item)\.js$|^web\/js\/views\/added-fat\.js$/, ['added-fat']],
  [/^web\/js\/(amounts|weighed|as-left)\.js$|^web\/js\/views\/amount\.js$/, ['amounts', 'added-fat', 'meals', 'days']],
  [/^web\/js\/clipboard\.js$|^web\/js\/views\/(shortcuts|shortcut-guide|own-keys|reading)\.js$/, ['shortcuts', 'people']],
  [/^web\/js\/start-watch\.js$|^tests\/web\/lib\/starting\.mjs$/, ['starting']],
  [/^web\/js\/version\.js$|^web\/sw\.js$/, ['version', 'repeating', 'questions']],
  [/^web\/js\/viewport\.js$/, ['layout']],
  [/^web\/js\/help\/|^web\/js\/captions\.js$|^web\/js\/views\/help\.js$|^web\/video\//, ['help']],
  // The server.
  [/^src\/(barcode|product|product_search|scan|lookup|open_food_facts)\.rs$|^src\/(open_food_facts\/\w+|http\/(barcodes|products)|store\/products)\.rs$|^tools\/fake-products\.py$/, ['barcodes']],
  [/^src\/suggestions\.rs$/, ['suggestions']],
  [/^src\/(patterns|room|chance|report|week|quarter|stretch|shares|told|overview|summary|habits|http\/large)\.rs$/, ['overview', 'troubles', 'suggestions']],
  [/^src\/(trend|need|target|keeping|waist)\.rs$|^src\/(http\/figure|store\/(waists|keepings|known))\.rs$/, ['goal', 'weight', 'overview']],
  [/^src\/(trouble|http\/troubles|store\/troubles)\.rs$/, ['troubles', 'overview']],
  [/^src\/(price|models)\.rs$/, ['people', 'help']],
  [/^src\/(password|refusals|throttle|auth|auth\/(second_step|proof|google)|google|google\/attempt|totp|export|activity|http\/(accounts|activity|models|second_step|google)|store\/(users|second_steps|google|model_calls))\.rs$/, ['people']],
  [/^src\/(http\/queries|store\/queries)\.rs$/, ['questions']],
  [/^src\/recipe\.rs$|^src\/(http|store)\/(drafts|meals)\.rs$/, ['recipes', 'repeating']],
  [/^src\/store\/corrections\.rs$/, ['corrections']],
  [/^src\/(notice|whole_grams)\.rs$|^src\/http\/(quick|personal_keys|bearer|crowd|doubts|read|rate)\.rs$|^src\/(auth\/keys|reading|store\/(personal_keys|by_hand))\.rs$/, ['shortcuts']],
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
