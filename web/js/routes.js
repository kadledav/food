// The addresses of the pages, what stands after "#/": this is the only place that
// knows what they may be and what they were called before. `main.js` says
// which view shows each of them; links to them are written where they stand.

export const ROUTES = {
  day: /^day\/(\d{4}-\d\d-\d\d)$/,
  entry: /^entry\/(\d{4}-\d\d-\d\d)\/(\d+)$/,
  editEntry: /^entry\/(\d{4}-\d\d-\d\d)\/(\d+)\/edit$/,
  newEntry: /^new\/(\d{4}-\d\d-\d\d)(?:\/(own|eaten|basic)\/(.+))?$/,
  mendEntry: /^mend\/([\w-]+)$/,
  again: /^again(?:\/(\d{4}-\d\d-\d\d))?$/,
  search: /^again\/(\d{4}-\d\d-\d\d)\/search(?:\/(.+))?$/,
  suggestions: /^suggestions(?:\/(\w+))?$/,
  helping: /^meal\/(\d+)\/helping(?:\/(new|suggestions|today|\d{4}-\d\d-\d\d))?$/,
  newRecipe: /^recipe\/new$/,
  recipe: /^recipe\/([\w-]+)$/,
  meal: /^meal\/(\d+)$/,
  foods: /^foods$/,
  food: /^foods\/(new|\d+)$/,
  question: /^question\/([\w-]+)$/,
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
  reading: /^reading$/,
  secondStep: /^second-step$/,
  google: /^google$/,
  settings: /^settings(?:\/(password))?$/,
};

/**
 * What the addresses were until 0.14, in Czech. People have them on the home
 * screen, in Shortcuts and among bookmarks, so they have to work for good.
 */
const RENAMED = [
  [/^den\/(\d{4}-\d\d-\d\d)$/, 'day/$1'],
  [/^zaznam\/(\d{4}-\d\d-\d\d\/\d+)$/, 'entry/$1'],
  [/^zaznam\/(\d{4}-\d\d-\d\d\/\d+)\/upravit$/, 'entry/$1/edit'],
  [/^novy\/(\d{4}-\d\d-\d\d(?:\/(?:own|eaten|basic)\/.+)?)$/, 'new/$1'],
  [/^oprava\/([\w-]+)$/, 'mend/$1'],
  [/^znovu(\/\d{4}-\d\d-\d\d)?$/, 'again$1'],
  [/^znovu\/(\d{4}-\d\d-\d\d)\/hledat(\/.+)?$/, 'again/$1/search$2'],
  [/^co-si-dat(\/\w+)?$/, 'suggestions$1'],
  [/^moje\/(\d+)$/, 'meal/$1'],
  [/^moje\/(\d+)\/kolik(\/\d{4}-\d\d-\d\d)?$/, 'meal/$1/helping$2'],
  [/^moje\/(\d+)\/kolik\/novy$/, 'meal/$1/helping/new'],
  [/^moje\/(\d+)\/kolik\/co-si-dat$/, 'meal/$1/helping/suggestions'],
  [/^moje\/(\d+)\/kolik\/dnes$/, 'meal/$1/helping/today'],
  [/^recept\/novy$/, 'recipe/new'],
  [/^recept\/([\w-]+)$/, 'recipe/$1'],
  [/^potraviny(\/\d+)?$/, 'foods$1'],
  [/^potraviny\/nova$/, 'foods/new'],
  [/^dotaz\/([\w-]+)$/, 'question/$1'],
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
  [/^cteni$/, 'reading'],
  [/^druhy-krok$/, 'second-step'],
  [/^nastaveni$/, 'settings'],
  [/^nastaveni\/heslo$/, 'settings/password'],
];

/** The present address of the page that `where` leads to; one that was never renamed stays, whether it is known or not. */
export function renewed(where) {
  const [old, present] = RENAMED.find(([pattern]) => pattern.test(where)) ?? [];
  return old ? where.replace(old, present) : where;
}
