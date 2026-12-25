// What the analyses are expected to cost. Everything follows from the two
// prices, which are measured on real photos with the default settings.

/** US cents for a usual analysis. */
export const ANALYSIS_CENTS = 0.1;
/** US cents for one after "Zkusit přesněji". */
export const THOROUGH_CENTS = 1.1;

const DAYS = 30;
const PHOTOS_A_DAY = [3, 5, 10];
const THOROUGH_A_MONTH = 10;

const twoPlaces = new Intl.NumberFormat('cs-CZ', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
const oneTwoPlaces = new Intl.NumberFormat('cs-CZ', { maximumFractionDigits: 2 });
const dollars = (cents) => (cents < 1 ? 'pod 0,01 $' : `${twoPlaces.format(cents / 100)} $`);

/**
 * Rows of [photos a day, dollars a month], up to the daily limit of the person,
 * which is the last one.
 */
export const monthly = (limit, cents = ANALYSIS_CENTS) =>
  [...PHOTOS_A_DAY.filter((count) => count < limit), limit].map((count) => [count, dollars(count * DAYS * cents)]);

export const MONTHLY = {
  title: 'Kolik to stojí za měsíc',
  about: `Odhad pro jednoho člověka, ${DAYS} dní a výchozí nastavení. Jeden rozbor vyjde asi na ${oneTwoPlaces.format(ANALYSIS_CENTS)} amerického centu.`,
  say: [
    'Jako fotka se počítá i *Můžu tohle?*, oprava větou, recept, jídelní lístek a tabulka z obalu. Dlouhý recept nebo lístek stojí víc.',
    `*Zkusit přesněji* je při výchozím nastavení dražší: ${THOROUGH_A_MONTH}× za měsíc přidá asi ${dollars(THOROUGH_A_MONTH * THOROUGH_CENTS)}.`,
    'Nic nestojí *Zapsat ručně*, *Čárový kód*, hledání, tvoje jídla ani *Znovu*.',
    'Kolik to bylo doopravdy, odhaduje v Nastavení *Spotřeba AI*. Přesnou částku zná Claude Console, kde jde nastavit i měsíční strop. Platí ten, čí klíč server používá.',
  ],
};
