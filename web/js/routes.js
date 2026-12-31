// The addresses of the pages, what stands after "#/": this is the only place that
// knows what they may be and what they were called before. `main.js` says
// which view shows each of them; links to them are written where they stand, and
// who needs to know which page is shown asks with `ROUTES`.

export const ROUTES = {
  day: /^day\/(\d{4}-\d\d-\d\d)$/,
  entry: /^entries\/(\d{4}-\d\d-\d\d)\/(\d+)$/,
  editEntry: /^entries\/(\d{4}-\d\d-\d\d)\/(\d+)\/edit$/,
  newEntry: /^new-entry\/(\d{4}-\d\d-\d\d)(?:\/(own|eaten|basic)\/(.+))?$/,
  fixEntry: /^fix\/([\w-]+)$/,
  again: /^again(?:\/(\d{4}-\d\d-\d\d))?$/,
  search: /^again\/(\d{4}-\d\d-\d\d)\/search(?:\/(.+))?$/,
  suggestions: /^suggestions(?:\/(\w+))?$/,
  portion: /^meals\/(\d+)\/portion(?:\/(new|suggestions|today|\d{4}-\d\d-\d\d))?$/,
  newRecipe: /^recipes\/new$/,
  recipe: /^recipes\/([\w-]+)$/,
  meal: /^meals\/(\d+)$/,
  foods: /^foods$/,
  food: /^foods\/(new|\d+)$/,
  question: /^questions\/([\w-]+)$/,
  scan: /^scan\/([\w-]+)$/,
  scanPackage: /^scan\/([\w-]+)\/package$/,
  package: /^package\/([\w-]+)$/,
  photos: /^photos$/,
  questions: /^questions$/,
  overview: /^overview(?:\/(weight))?$/,
  report: /^report$/,
  goal: /^goal$/,
  accounts: /^accounts$/,
  help: /^help$/,
  account: /^accounts\/(\d+)$/,
  spending: /^spending$/,
  shortcuts: /^shortcuts$/,
  readingKeys: /^reading-keys$/,
  secondStep: /^second-step$/,
  google: /^google$/,
  settings: /^settings(?:\/(password))?$/,
};

/**
 * What the addresses were at first, in Czech. People have them on the home
 * screen, in Shortcuts and among bookmarks, so they have to work for good.
 */
const RENAMED = [
  [/^den\/(\d{4}-\d\d-\d\d)$/, 'day/$1'],
  [/^zaznam\/(\d{4}-\d\d-\d\d\/\d+)$/, 'entries/$1'],
  [/^zaznam\/(\d{4}-\d\d-\d\d\/\d+)\/upravit$/, 'entries/$1/edit'],
  [/^novy\/(\d{4}-\d\d-\d\d(?:\/(?:own|eaten|basic)\/.+)?)$/, 'new-entry/$1'],
  [/^oprava\/([\w-]+)$/, 'fix/$1'],
  [/^znovu(\/\d{4}-\d\d-\d\d)?$/, 'again$1'],
  [/^znovu\/(\d{4}-\d\d-\d\d)\/hledat(\/.+)?$/, 'again/$1/search$2'],
  [/^co-si-dat(\/\w+)?$/, 'suggestions$1'],
  [/^moje\/(\d+)$/, 'meals/$1'],
  [/^moje\/(\d+)\/kolik(\/\d{4}-\d\d-\d\d)?$/, 'meals/$1/portion$2'],
  [/^moje\/(\d+)\/kolik\/novy$/, 'meals/$1/portion/new'],
  [/^moje\/(\d+)\/kolik\/co-si-dat$/, 'meals/$1/portion/suggestions'],
  [/^moje\/(\d+)\/kolik\/dnes$/, 'meals/$1/portion/today'],
  [/^recept\/novy$/, 'recipes/new'],
  [/^recept\/([\w-]+)$/, 'recipes/$1'],
  [/^potraviny(\/\d+)?$/, 'foods$1'],
  [/^potraviny\/nova$/, 'foods/new'],
  [/^dotaz\/([\w-]+)$/, 'questions/$1'],
  [/^dotazy$/, 'questions'],
  [/^kod\/([\w-]+)$/, 'scan/$1'],
  [/^kod\/([\w-]+)\/obal$/, 'scan/$1/package'],
  [/^obal\/([\w-]+)$/, 'package/$1'],
  [/^fotky$/, 'photos'],
  [/^prehled$/, 'overview'],
  [/^prehled\/vaha$/, 'overview/weight'],
  [/^pro-lekare$/, 'report'],
  [/^cil$/, 'goal'],
  [/^ucty(\/\d+)?$/, 'accounts$1'],
  [/^napoveda$/, 'help'],
  [/^spotreba$/, 'spending'],
  [/^zkratky$/, 'shortcuts'],
  [/^cteni$/, 'reading-keys'],
  [/^druhy-krok$/, 'second-step'],
  [/^nastaveni$/, 'settings'],
  [/^nastaveni\/heslo$/, 'settings/password'],
];

/** The present address of the page that `where` leads to; one that was never renamed stays, whether it is known or not. */
export function renewed(where) {
  const [old, present] = RENAMED.find(([pattern]) => pattern.test(where)) ?? [];
  return old ? where.replace(old, present) : where;
}
