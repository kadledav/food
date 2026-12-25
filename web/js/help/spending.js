// What the analyses are expected to cost. What one costs says the server, with
// the models that the account has: the prices are in src/price.rs, the expected
// tokens in src/models.rs.

import { dollars, number } from '../format.js';

const DAYS = 30;
const PHOTOS_A_DAY = [3, 5, 10];
const THOROUGH_A_MONTH = 10;

/** Millionths of a dollar in a cent. */
const CENT = 10_000;
const about = (cost) => (cost < CENT ? dollars(cost) : `asi ${dollars(cost)}`);
const eachWords = (cost) => (cost < CENT / 10 ? 'na necelou desetinu amerického centu' : `asi na ${number(cost / CENT)} amerického centu`);

/** Rows of [photos a day, dollars a month], up to the daily limit of the person, which is the last one. */
export const monthly = (limit, cost) =>
  [...PHOTOS_A_DAY.filter((count) => count < limit), limit].map((count) => [count, dollars(count * DAYS * cost)]);

function thoroughWords({ meal, precise }) {
  if (precise === null) return false;
  if (precise > meal) return `*Zkusit přesněji* je dražší: ${THOROUGH_A_MONTH}× za měsíc stojí ${about(THOROUGH_A_MONTH * precise)}.`;
  return precise === meal ? '*Zkusit přesněji* stojí stejně.' : '*Zkusit přesněji* stojí míň.';
}

/**
 * The costs of an account in words: {title, about, rows, say}, without rows when
 * nobody knows them. `costs` are of one analysis as the server says them, in
 * millionths of a dollar, null when it does not.
 */
export function monthlyCosts({ limit, costs }) {
  const isKnown = costs?.meal != null;
  const isSame = isKnown && [costs.label, costs.dishes, costs.recipe].every((cost) => cost === costs.meal);
  return {
    title: 'Kolik to stojí za měsíc',
    about: isKnown ? `Odhad pro ${DAYS} dní a pro modely, které má tvůj účet nastavené. Jeden rozbor vyjde ${eachWords(costs.meal)}.` : 'Kolik stojí jeden rozbor tvého účtu, teď aplikace neví.',
    rows: isKnown ? monthly(limit, costs.meal) : [],
    say: [
      isKnown && (isSame ? 'Jako fotka se počítá i *Můžu tohle?*, oprava větou, recept, jídelní lístek a tabulka z obalu. Dlouhý recept nebo lístek stojí víc.'
        : 'Jako fotka se počítá i oprava větou. *Můžu tohle?*, jídelní lístek, recept a tabulka z obalu můžou stát jinak, mají u tvého účtu jiné nastavení.'),
      isKnown && thoroughWords(costs),
      'Nic nestojí *Zapsat ručně*, *Čárový kód*, hledání, tvoje jídla ani *Znovu*.',
      'Kolik to bylo doopravdy, odhaduje v Nastavení *Spotřeba AI*. Přesnou částku zná Claude Console, kde jde nastavit i měsíční strop. Platí ten, čí klíč server používá.',
    ].filter(Boolean),
  };
}
