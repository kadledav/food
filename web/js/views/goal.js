// "Můj cíl": what the person wants, and what follows from it for a day.

import { ApiError, energy } from '../api.js';
import { confirmed, fill, h, icon, notice } from '../dom.js';
import { amount, field, form, numberOf } from '../form.js';
import { grams, kcal, kilograms, listed, now, typed } from '../format.js';
import { changePerson, loadPerson } from '../person.js';
import { storeWeight } from '../weight.js';
import { cannotGoLower } from './need.js';

const GOALS = [['lose', 'Zhubnout'], ['keep', 'Držet váhu'], ['gain', 'Přibrat'], ['', 'Bez cíle']];
const PACES = [['0.25', '0,25 kg týdně'], ['0.5', '0,5 kg týdně']];
const SEXES = [['female', 'Žena'], ['male', 'Muž']];
const ACTIVITIES = [
  ['sedentary', 'Většinu dne sedím'], ['light', 'Trochu se projdu'], ['moderate', 'Hýbu se každý den'],
  ['high', 'Hodně sportuju nebo chodím'], ['very_high', 'Těžká práce nebo trénink'],
];
/** [name, label, how to write it, as the server says it: "Tak málo tuku …"] */
const VALUES = [
  ['kcal', 'Energie (kcal)', kcal, 'energie'], ['protein', 'Bílkoviny (g)', grams, 'bílkovin'], ['carbs', 'Sacharidy (g)', grams, 'sacharidů'],
  ['fat', 'Tuky (g)', grams, 'tuku'], ['fiber', 'Vláknina (g)', grams, 'vlákniny'],
];

/** Why a value is not simply what the goal would give. */
const ENERGY_WHY = {
  floor: 'Míň aplikace nenavrhne, bylo by to málo. Hubnutí proto půjde pomaleji než zvolené tempo.',
  resting: 'Tolik potřebuje tělo i v klidu, míň aplikace nenavrhne. Hubnutí proto půjde pomaleji než zvolené tempo.',
  too_little: 'Rychleji to nejde, jídla by bylo málo. Hubnutí proto půjde o něco pomaleji.',
  target_weight: 'Cílová váha už je blízko nebo na ní jsi, proto se počítá skoro tolik, aby váha zůstala.',
  underweight: 'Váha je na spodní hranici zdravého rozmezí, proto se dál neubírá.',
  under_healthy: 'Váha je pod zdravým rozmezím, proto se nic neubírá. Nejlíp ti s tím poradí lékař.',
  minor: 'Do osmnácti let aplikace neubírá nic.',
};
const PROTEIN_WHY = { reference_weight: 'Bílkoviny se počítají ze zdravé váhy pro tvou výšku, ne z celé.' };
const FAT_WHY = { diet: 'Tuk určuje denní limit tvé diety.', minimum: 'Míň tuku aplikace nenavrhne, trochu ho tělo potřebuje.' };
/** What is said about values set by hand, `what` is "tuku a vlákniny". */
const BY_HAND_WHY = {
  under_minimum: (what) => `Tak málo ${what} aplikace nepovažuje za bezpečné. Domluv se na tom s lékařem, nebo pole vymaž a nech to spočítat.`,
  over_maximum: (what) => `Tolik ${what} aplikace nepovažuje za rozumné. Domluv se na tom s lékařem, nebo pole vymaž a nech to spočítat.`,
};

/** The goal in a few words, for Settings. */
export function goalWords({ profile, target }) {
  const goal = GOALS.find(([key]) => key === (profile.goal ?? ''))[1];
  const pace = profile.goal === 'lose' ? ` ${PACES.find(([key]) => Number(key) === (profile.pace ?? 0.25))[1]}` : '';
  return `${goal}${pace}${target ? `, ${kcal(target.kcal)} na den` : ''}`;
}

/** One of a few, as buttons of a radio group. */
function choice(name, title, options, value, onchange = () => {}) {
  const inputs = options.map(([key]) => h('input', { type: 'radio', name, value: key, checked: key === value, class: 'visually-hidden', onchange }));
  return {
    element: h('fieldset', { class: 'one-of' }, h('legend', {}, title),
      h('div', { class: 'choices' }, options.map(([, label], index) => h('label', {}, inputs[index], h('span', {}, label))))),
    read: () => inputs.find((input) => input.checked)?.value ?? null,
  };
}

const select = (id, options, value) => {
  const element = h('select', { id }, h('option', { value: '' }, 'Vyber'), options.map(([key, label]) => h('option', { value: key }, label)));
  element.value = value ?? '';
  return element;
};

/** The bounds under which the target cannot go. */
const LOWEST = ['floor', 'resting', 'too_little'];

/** What the diary and the weight say to a target that cannot go lower; null also when it is not known. */
async function lowestWords({ target, profile }) {
  if (profile.goal !== 'lose' || !LOWEST.includes(target?.bounds?.kcal)) return null;
  const { reason } = await energy().catch(() => ({}));
  return cannotGoLower({ reason }) ? reason.message : null;
}

/** What the server counted, and why it is so. `lowest` are words that say more than the bound of the energy. */
function targets({ target, profile }, lowest) {
  if (!target) return profile.goal && h('p', { class: 'hint' }, 'Denní cíl se spočítá, až bude vyplněná výška, váha, rok narození, pohlaví a pohyb.');
  const bounds = target.bounds ?? {};
  const why = [lowest ?? ENERGY_WHY[bounds.kcal], PROTEIN_WHY[bounds.protein], FAT_WHY[bounds.fat]].filter(Boolean);
  const warnings = Object.entries(BY_HAND_WHY).map(([bound, words]) => {
    const names = VALUES.filter(([name]) => bounds[name] === bound).map(([, , , said]) => said);
    return names.length > 0 && words(listed(names));
  }).filter(Boolean);
  return [
    h('h2', {}, 'Na den z toho vychází'),
    h('dl', { class: 'targets' }, VALUES.map(([name, label, write]) => h('div', {},
      h('dt', {}, label.replace(/ \(.*/, '')),
      h('dd', {}, write(target[name]), profile.manual[name] !== null && h('small', {}, ' zadáno ručně'))))),
    warnings.map((words) => h('p', { class: 'incomplete' }, icon('careful'), h('span', {}, words))),
    why.map((words) => h('p', { class: 'hint' }, words)),
  ];
}

export async function goal({ guard }) {
  let stored = await loadPerson();
  const { profile } = stored;
  const lone = (id, value, more) => amount(id, value ?? NaN, more);
  const height = lone('height', profile.height_cm);
  const born = h('input', { id: 'born', inputmode: 'numeric', maxlength: 4, autocomplete: 'off', placeholder: 'třeba 1985', value: profile.birth_year ?? '' });
  const weight = stored.weight_kg === null ? lone('goal-weight', null) : null;
  const wished = lone('wished', profile.target_weight_kg);
  const activity = select('activity', ACTIVITIES, profile.activity);
  const sex = choice('sex', 'Pohlaví pro výpočet', SEXES, profile.sex);
  const pace = choice('pace', 'Jak rychle', PACES, String(profile.pace ?? 0.25));
  const manual = Object.fromEntries(VALUES.map(([name]) => [name, lone(`manual-${name}`, profile.manual[name])]));

  const paceBox = h('div', { class: 'part' }, pace.element,
    h('p', { class: 'hint' }, 'Pomalé tempo se dá vydržet a jídla při něm zůstane dost. Rychlejší aplikace nenabízí.'));
  const wishedBox = field('Cílová váha (kg)', wished, 'Nepovinná. Podle ní Přehled odhadne, kdy tam asi budeš.');
  const about = h('div', { class: 'part' });
  const wants = choice('goal', 'Co chceš', GOALS, profile.goal ?? '', () => adapt());
  const adapt = () => {
    paceBox.hidden = wants.read() !== 'lose';
    wishedBox.hidden = !['lose', 'gain'].includes(wants.read());
    about.hidden = wants.read() === '';
    byHand.hidden = about.hidden;
  };
  about.append(
    h('div', { class: 'pair' }, field('Výška (cm)', height), field('Rok narození', born)),
    weight ? field('Váha dnes (kg)', weight) : h('p', { class: 'hint' }, `Počítá se s váhou z Přehledu, naposledy ${kilograms(stored.weight_kg)}.`),
    sex.element, field('Pohyb', activity));

  const result = h('section', {});
  /** Back to the energy that the form gives, after a proposal of the overview was accepted. */
  const asComputed = async () => {
    stored = await changePerson({ adjustment_kcal: 0 });
    showResult();
    notice('Cíl se zase počítá jen z údajů nahoře.');
  };
  const adjusted = ({ target, profile: { adjustment_kcal: more, manual: { kcal: own } } }) => target && more !== 0 && own === null && h('div', { class: 'part' },
    h('p', { class: 'hint' }, `Energie je upravená o\u00a0${kcal(Math.abs(more))} ${more > 0 ? 'nahoru' : 'dolů'} podle zápisů a\u00a0váhy.`),
    h('button', { type: 'button', onclick: asComputed }, 'Zrušit úpravu'));
  const drawResult = (lowest = null) => {
    fill(result, targets(stored, lowest), adjusted(stored));
    result.hidden = result.childElementCount === 0;
    // An empty field is the computed value, so it shows which one it is.
    for (const [name] of VALUES) manual[name].placeholder = stored.target ? typed(stored.target[name]) : '';
  };
  /** Nobody waits for what the diary says to it. */
  const showResult = () => {
    drawResult();
    const about = stored;
    lowestWords(about).then((words) => words && about === stored && drawResult(words));
  };
  showResult();

  const asNumber = (input, words) => {
    if (input.value.trim() === '') return null;
    const value = numberOf(input.value);
    if (Number.isFinite(value)) return value;
    throw Object.assign(new ApiError(words, 422), { input });
  };
  const read = () => ({
    goal: wants.read() || null,
    pace: Number(pace.read()),
    target_weight_kg: asNumber(wished, 'Cílovou váhu zadej jako číslo, třeba 62.'),
    height_cm: asNumber(height, 'Výšku zadej v centimetrech, třeba 172.'),
    birth_year: asNumber(born, 'Rok narození zadej celý, třeba 1985.'),
    sex: sex.read(),
    activity: activity.value || null,
    manual: Object.fromEntries(VALUES.map(([name]) => [name, asNumber(manual[name], 'Zadej číslo, nebo nech pole prázdné.')])),
  });
  const inputs = [height, born, wished, activity, ...Object.values(manual), ...(weight ? [weight] : [])];
  const state = () => JSON.stringify([wants.read(), pace.read(), sex.read(), inputs.map(({ value }) => value.trim())]);
  let saved = state();
  guard(async () => state() === saved || confirmed('Odejít bez uložení?', 'Změny cíle ještě nejsou uložené.', 'Odejít', 'Zůstat'));

  /** The sentence of the server says which field it is about. */
  const culprit = ({ message, input }) => {
    const ofHand = VALUES.find(([, , , said]) => new RegExp(`^(tak málo|tolik) ${said}`, 'i').test(message))?.[0]
      ?? (/^energie/i.test(message) ? 'kcal' : /^cíle v gramech/i.test(message) ? 'protein' : null);
    const about = input ?? manual[ofHand] ?? [
      [/narození/i, born], [/výšk/i, height], [/cílov|nízká váha/i, wished], [/^váh/i, weight],
    ].find(([words, one]) => one?.isConnected && !one.closest('[hidden]') && words.test(message))?.[1] ?? null;
    // What is wrong has to be seen, also without a goal.
    if (byHand.contains(about)) Object.assign(byHand, { hidden: false, open: true });
    return about;
  };

  const byHand = h('details', { class: 'part', open: Object.values(profile.manual).some((value) => value !== null) },
    h('summary', {}, 'Zadat hodnoty ručně'),
    h('div', { class: 'part' },
      h('p', { class: 'hint' }, 'Třeba od lékaře nebo nutriční terapeutky. Prázdné pole se počítá samo.'),
      h('div', { class: 'pair' }, VALUES.map(([name, label]) => field(label, manual[name])))));

  adapt();

  const save = async () => {
    const changes = read();
    const kg = weight?.isConnected ? asNumber(weight, 'Váhu zadej v kilogramech, třeba 65,4.') : null;
    if (kg !== null && await storeWeight(now().date, kg) === 'refused') return;
    stored = await changePerson(changes);
    saved = state();
    showResult();
    notice('Uloženo.');
    if (!result.hidden) result.scrollIntoView({ block: 'center' });
  };

  return h('section', { class: 'plain-page goal' },
    h('h1', {}, 'Můj cíl'),
    form({ button: 'Uložit', culprit, onsubmit: save, back: h('a', { class: 'button', href: '#/nastaveni' }, 'Zpět') },
      wants.element, paceBox, wishedBox, about, result, byHand));
}
