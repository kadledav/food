// What the help says about the news of version 0.9.0, in one place until they
// are all there: a name that changes on the screens is changed here. The names
// that no screen has yet are listed in the suite help-names.

/** How long the large photo of a meal is kept; then only its thumbnail stays. */
export const LARGE_PHOTO_DAYS = 90;

/** What else goes to Open Food Facts, for the part about the internet. */
export const SEARCHED_WORDS = 'po klepnutí na *Hledat výrobky* nebo klávesu Hledat tam jdou slova, která jsou v poli hledání';

/** What else the model finds out, for the part about it. */
export const MORE_VALUES = 'k tomu nasycené tuky, cukry a sůl, když se to dá poznat';

/** What the administrator sees of the others, for the part about it. */
export const seenByAdmin = (at) => `U každého účtu vidí, který den byl naposledy použitý a kolik dní a jídel je v něm zapsaných${at.analyses || at.isOff ? ', a taky kolik bylo rozborů a asi za kolik' : ''}. Co kdo jedl, mezi tím není.`;

const NUTRITION = {
  name: 'Výživové hodnoty', also: 'tabulka den dne jidlo soucet kj kcal kalorie nasycene nenasycene cukry vlaknina bilkoviny sul ziviny energie',
  say: ['Tabulka jako na obalu: energie v kJ i kcal, tuky a z toho nasycené a nenasycené, sacharidy a z toho cukry, vláknina, bílkoviny a sůl.',
    'Je u každého jídla dole, když ho otevřeš, většinou i přepočtená na 100 g. To hlavní je hned nahoře: co mělo tohle jídlo a vedle kolik je toho s ním za celý den. Za celý den se rozbalí po klepnutí na přehled nahoře na dnešku, vpravo je u něj *Víc*. Pak se jmenuje *Výživové hodnoty dne*.',
    '„Neví se“ není nula, jen tu hodnotu nikdo neuvedl. „Aspoň“ znamená, že u něčeho hodnota chybí a ve skutečnosti je to víc. „Nejvýš“ je u nenasycených tuků, když se u něčeho neví, kolik je nasycených. „Asi“ je u nenasycených tuků, které aplikace dopočítává.',
    'Nasycené tuky, cukry a sůl jsou jen pro přehled. Limity ani rady s nimi nepočítají.'],
};

const SEARCH = {
  name: 'Hledat', also: 'najit hledani nazev jmeno jidlo potravina',
  say: ['Najde jídlo podle názvu, i bez diakritiky. Už při psaní ukazuje tvoje jídla a běžné potraviny, jako rohlík nebo jablko. To funguje i bez signálu.',
    'Z tvých jídel najde všechno za poslední rok (nejvýš 2000 různých jídel a 2000 potravin). Bez signálu jen to, co telefon zná, a\u00a0napíše, ze kterého dne to je.',
    (at) => at.products && 'Věci z obchodu přidá až *Hledat výrobky*.'],
  to: [(at) => `#/again/${at.today}/search`, 'Otevřít hledání'],
};

const BY_NAME = {
  name: 'Hledat výrobky', only: (at) => at.products, also: 'hledat nazev znacka open food facts jmeno vyrobku',
  say: ['Najde výrobek podle názvu nebo značky, když nemáš po ruce obal. Tlačítko je pod *Hledat* a taky pod *Přidat položku*, když jídlo skládáš ručně. Napiš, co hledáš, a klepni. Teprve potom se slova pošlou do Open Food Facts, veřejného seznamu výrobků.',
    'Klepnutím se výrobek otevře stejně jako po načtení kódu a řekneš, kolik toho bylo. Když tam tuk nebo energie nejsou, je to u výrobku napsané.',
    (at) => `Potřebuje signál.${at.analyses ? ' Z denního počtu rozborů nic neubere.' : ''}`],
};

const SPENDING = {
  name: 'Spotřeba AI', only: (at) => at.analyses || at.isOff, also: 'cena penize kolik stoji pocet rozboru utrata tokeny',
  say: ['Kolik tvých rozborů bylo dnes, tento týden a měsíc a kolik asi stály, i zpátky po týdnech a měsících. Cena je odhad.',
    (at) => at.admin && 'Jsou tu jen tvoje čísla. Ostatní účty jsou pod *Spravovat účty*.'],
  to: ['#/spending', 'Otevřít spotřebu'],
};

const LIMIT_OF_ACCOUNT = {
  name: 'Rozborů za den', only: (at) => at.admin && (at.analyses || at.isOff), also: 'denni pocet limit ucet ai spravce omezit vypnout',
  say: ['Jen pro správce. V *Spravovat účty* klepni na účet. Prázdné pole znamená počet nastavený pro celý server, nula rozbory vypne.',
    'I bez rozborů jde zapisovat ručně, čárovým kódem, přes *Hledat* a z jídel, která už v deníku byla.'],
};

const MODELS = {
  name: 'Rozbory přes AI', only: (at) => at.admin && (at.analyses || at.isOff), also: 'model nejlevnejsi levny vlastni usili haiku sonnet spravce',
  say: ['Jen pro správce, na stejném místě jako denní počet. *Levný* je výchozí: běžný rozbor dělá levný model a *Zkusit přesněji* silnější. *Nejlevnější* nechá všechno na levném. *Vlastní* dovolí vybrat ze tří modelů a určit úsilí pro každý druh rozboru.',
    'Silnější model stojí mnohem víc a lepší odhad nezaručuje. Změna platí od dalšího rozboru.'],
};

/** The items by the group of buttons.js that they belong to. */
export const ADDED = {
  zapsat: [SEARCH],
  vyrobek: [BY_NAME],
  jidlo: [NUTRITION],
  nastaveni: [SPENDING, LIMIT_OF_ACCOUNT, MODELS],
};
