// What the help says: the everyday way and what each button does. Only words,
// how they are shown is in views/help.js.
//
// A name between stars stands on the screen exactly like that, and so does the
// `name` of an item; the suite help-names watches it. What has no name there
// has a `title`. `say` are the paragraphs, `to` is an address with the words of
// the link, `only` says for whom the item is, and `also` are other words that
// somebody may look for.
//
// All of it may depend on `at`: {analyses, isOff, limit, products, google, diet, admin},
// see `present` in views/help.js.

const hasAi = (at) => at.analyses;
const onDiet = (at) => at.diet;
/** The button in the bar that opens everything besides a photo. */
const menu = (at) => (at.analyses ? '*Jinak*' : '*Zapsat jídlo*');

/** The first steps: [what to do, how]. */
export const STEPS = (at) => (at.analyses ? [
  ['Vyfoť jídlo', 'Klepni dole na *Vyfotit* a potvrď fotku. Jídlo je hned zapsané, nic dalšího není potřeba.'],
  ['Přečti výsledek', at.diet
    ? 'Za pár vteřin je u jídla, kolik má tuku a jestli je v pohodě. Velké číslo nahoře říká, kolik tuku dnes ještě zbývá.'
    : 'Za pár vteřin je u jídla, kolik má energie a co v něm je. Nahoře je součet za celý den.'],
  ['Oprav, co nesedí', 'Klepni na jídlo a dole na *Opravit*. Stačí jedna věta, třeba „bylo to na másle“.'],
  ['Zeptej se předem', 'Nevíš, jestli si to dát? *Můžu tohle?* odpoví podle fotky jídla nebo jídelního lístku a do deníku nic nezapíše.'],
] : [
  ['Klepni na Zapsat jídlo', 'Tlačítko *Zapsat jídlo* je dole na dnešku.'],
  ['Vyber, jak', '*Čárový kód* je na věci z obchodu, *Zapsat ručně* na všechno ostatní. Co jíš často, najdeš pod *Další jídla*.'],
  ['Oprav, co nesedí', 'Klepni na jídlo a dole na *Opravit*.'],
]);

const WRITING = [
  {
    name: 'Vyfotit', only: hasAi, also: 'foto fotka fotak kamera zapsat jidlo',
    say: ['Zapíše jídlo z fotky. Otevře se fotoaparát, potvrdíš fotku a jídlo je v deníku. Hodnoty se za pár vteřin doplní samy, aplikaci můžeš mezitím zavřít.',
      'Když je zrovna zobrazený jiný den než dnešek, aplikace se nejdřív zeptá, kdy to bylo.'],
    to: ['#/', 'Otevřít dnešek'],
  },
  {
    name: 'Přidat poznámku', only: hasAi, also: 'popis popisek doplnit zmenit rozpoznat znovu spatne jidlo',
    say: ['Je u jídla hned po vyfocení a kdykoli potom na jeho obrazovce nahoře, i ve starších dnech. Napiš, co to je nebo co z fotky není vidět, třeba „kuřecí, smažené na oleji“. Když už u jídla hodnoty jsou, rozpozná se znovu z fotky a poznámky a výsledek nahradí to, co tam bylo. Vrátit to jde po otevření jídla.',
      'Hodnoty, které už jsou upravené, poznámka jen opraví. *Rozpoznat znovu* je udělá celé od začátku. Na obrazovce takového jídla je místo poznámky *Opravit*.',
      'Váhu těstovin, rýže, luštěnin, krup a kuskusu piš za sucha, jak se váží před vařením: „100 g špaget“ je 100 g suchých. U jídla pak bude váha po uvaření, asi dvakrát až třikrát větší. Když je vážíš uvařené, připiš to.'],
  },
  {
    name: 'Vrátit', also: 'zpet omyl smazat',
    say: ['Vezme zpátky, co je právě zapsané nebo smazané. Hodí se po klepnutí omylem.'],
  },
  {
    name: 'Jinak', only: hasAi, also: 'dalsi moznosti nabidka',
    say: ['Otevře všechno, co jde zapsat i bez nové fotky: *Galerie*, *Napsat*, *Hledat*, *Čárový kód*, jídla, která už v deníku byla, váhu a potíže.'],
  },
  {
    name: 'Zapsat jídlo', only: (at) => !at.analyses, also: 'dalsi moznosti nabidka',
    say: ['Otevře všechno, co jde zapsat: *Hledat*, *Čárový kód*, jídla, která už v deníku byla, *Zapsat ručně*, váhu a potíže.'],
  },
  {
    name: 'Galerie', only: hasAi, also: 'fotky z telefonu vic fotek stara fotka',
    say: ['Vezme fotku, kterou už v telefonu máš. Čas nabídne podle toho, kdy vznikla.',
      'Najednou jde vybrat až 10 fotek. *Jedno jídlo* spojí polévku, hlavní jídlo nebo dva pohledy do jednoho zápisu, *Každá zvlášť* udělá z každé fotky jídlo samostatné.'],
  },
  {
    name: 'Napsat', only: hasAi, also: 'text slovy bez fotky popsat',
    say: ['Místo fotky stačí věta, třeba „dva rohlíky s máslem“. Čím přesněji napíšeš množství, tím lepší odhad. Váha těstovin, rýže, luštěnin, krup a kuskusu je za sucha, pokud nepřipíšeš, že jsou uvařené.'],
  },
  {
    name: 'Zapsat ručně', also: 'rucne potraviny slozit gramy hodnoty kusy kus ks limit varovani',
    say: ['Jídlo poskládáš z potravin a gramů. Běžné potraviny, jako rohlík nebo jablko, aplikace zná sama. Žádný odhad se nedělá a nic to nestojí.',
      'U věcí, které se jedí po kusech, třeba rohlík, vejce nebo jablko, jde místo gramů napsat počet kusů, i 1,5. Gramy se dopočítají a platí ty, které jsou vidět.',
      (at) => at.diet && 'Když je v jídle víc tuku než limit na jídlo, nebo víc, než ten den ještě zbývá, je to dole napsané už před uložením. Když tam nic není, neznamená to, že je jídlo v pořádku.'],
    to: [(at) => `#/new-entry/${at.today}`, 'Zapsat ručně'],
  },
];

const ASKING = [
  {
    name: 'Můžu tohle?', only: hasAi, also: 'dotaz zeptat predem jidelni listek menu restaurace muzu si dat',
    say: [
      'Zeptá se ještě před jídlem. Vyfoť talíř, obal nebo jídelní lístek, fotka se pošle hned.',
      (at) => (at.diet ? 'Odpověď je *V pohodě*, *Opatrně*, nebo *Radši ne*, k tomu kolik je v tom tuku a jaká část se ještě vejde. Jídla z lístku seřadí od nejvhodnějšího.'
        : 'Dozvíš se, co v tom nejspíš je a kolik to má energie.'),
      'Do deníku se nic nezapíše, dokud neklepneš na *Dám si tohle*. Zeptat se jde i větou nebo fotkou z telefonu, obojí je pod *Jinak*. I tady je váha těstovin, rýže, luštěnin, krup a kuskusu za sucha, pokud nepřipíšeš, že jsou uvařené.',
    ],
    to: ['#/', 'Otevřít dnešek'],
  },
  {
    title: 'V pohodě, Opatrně, Radši ne', only: (at) => at.analyses && at.diet, also: 'barvy slova verdikt cervena oranzova',
    say: ['*V pohodě*: tuk se s rezervou vejde a nic jiného proti jídlu nemluví.',
      '*Opatrně*: tuk je blízko limitu na jedno jídlo a možná i přes něj, nebo je ho víc, než dnes zbývá.',
      '*Opatrně* je i jídlo smažené, smetanové, ostré, nadýmavé, z tučného masa nebo s alkoholem, a taky když se o něm něco neví.',
      '*Radši ne*: tuku je nejspíš víc než tvůj limit na jedno jídlo, i s tím, co už k němu bylo.'],
  },
  {
    name: 'Dám si tohle', only: hasAi, also: 'zapsat z dotazu',
    say: ['Zapíše jídlo z dotazu do deníku. Jen řekneš, kolik si dáš. Nový odhad se nedělá.'],
  },
  {
    name: 'Minulé dotazy', only: hasAi, also: 'historie otazky drive',
    say: ['Tvoje dotazy za posledních 30 dní. Pak se smažou i s fotkou, zapsaná jídla zůstanou.'],
    to: ['#/questions', 'Otevřít minulé dotazy'],
  },
];

const AGAIN = [
  {
    name: 'Znovu', also: 'opakovat vsechna jidla co jim casto stejne jidlo',
    say: ['Tvoje uložená jídla a k nim až 30 různých jídel, která byla v deníku za poslední tři měsíce nejčastěji. Když začneš psát, hledá se ve všem za poslední rok (nejvýš 2000 různých jídel a 2000 potravin). Ještě starší otevři v\u00a0jeho dni a\u00a0zvol *Zapsat znovu teď*.',
      'Klepnutím se jídlo zapíše stejně jako minule, bez focení a bez nového odhadu.',
      'U receptu jsou navíc tři tečky na jiné množství, u vlastního jídla tužka na úpravu. Jídla, která jsou jen v deníku, nic z toho nemají. U nich po zapsání změníš *Kolik z toho bylo*.'],
    to: ['#/again', 'Otevřít Znovu'],
  },
  {
    name: 'Jako obvykle', also: 'snidane navrh radek obvykle jidlo',
    say: ['Řádek na dnešku s tím, co v tuhle dobu jíš skoro pořád. Objeví se jen tehdy, když to v deníku za měsíc bylo aspoň čtyřikrát a dnes ještě není. Samo se nic nezapíše.'],
  },
  {
    name: 'Co si dát', also: 'navrh napad co jist doporuceni',
    say: [(at) => (at.diet ? 'Vybere z tvých častých jídel ta, která se dnes ještě celá vejdou. U ostatních řekne, proč ne.' : 'Nabídne jídla, která jíš často. Klepnutím se zapíšou.'),
      'Potřebuje signál.'],
    to: ['#/suggestions', 'Otevřít Co si dát'],
  },
  {
    name: 'Nový recept', only: hasAi, also: 'hrnec vareni porce recepty uvarit',
    say: ['Když vaříš na víckrát. Napiš suroviny nebo recept vyfoť, klepni na *Přečíst* a zkontroluj výsledek. Příště už jen řekneš, kolik porcí nebo gramů to bylo.',
      (at) => at.diet && 'U hrnce je i *Příště lehčí*: která surovina přidává nejvíc tuku a co udělá, když jí dáš míň.'],
    to: ['#/recipes/new', 'Otevřít nový recept'],
  },
  {
    name: 'Vlastní potraviny', also: 'vyrobky zapamatovane opravy zapomenout hodnoty na 100 g',
    say: ['Výrobky a potraviny s hodnotami, které jsou od tebe nebo z obalu. Nabídnou se, když jídlo skládáš ručně, a podle čárového kódu mají přednost.',
      'Jsou tu i *Zapamatované opravy*. Když jednou opravíš hodnoty nějaké potraviny, aplikace je u stejné věci příště nabídne.',
      'Když je toho víc, než se vejde na obrazovku, je nahoře hledání. Hledá v potravinách i v opravách.'],
    to: ['#/foods', 'Otevřít vlastní potraviny'],
  },
];

const PRODUCTS = [
  {
    name: 'Čárový kód', also: 'ean obal vyrobek obchod skenovat nacist',
    say: [(at) => `Na věci v obalu z obchodu. Namiř telefon na kód, přečte se sám. Hodnoty jsou opsané z obalu, takže bývají přesnější než odhad.${at.analyses ? ' Z denního počtu rozborů nic neubere.' : ''}`,
      'Když kamera nejde, použij *Vyfotit kód*, nebo opiš *Čísla pod kódem*. Potom vybereš, kolik toho bylo.'],
  },
  {
    title: 'Když výrobek nikdo nezná', also: 'nenalezeno opsat z obalu tabulka hodnot vyfotit tabulku nezname',
    say: [(at) => (at.analyses ? '*Vyfotit tabulku*: vyfoť tabulku hodnot na obalu a zkontroluj přečtená čísla. *Opsat z obalu*: čísla napíšeš po svém.' : '*Opsat z obalu*: čísla z tabulky na obalu napíšeš po svém.'),
      'Výrobek se uloží mezi *Vlastní potraviny* a příště stačí jen kód.'],
  },
  {
    name: 'Je v tom něco z tohohle?', only: onDiet, also: 'smazene smetana ostre otazka vyrobek',
    say: ['Otázka na to, co se z tabulky na obalu nepozná: jestli je to třeba smažené nebo smetanové. Bez odpovědi aplikace neřekne, že je to v pohodě.'],
  },
  {
    name: 'Rozebrat fotku', only: hasAi, also: 'kod na fotce jidlo v obalu',
    say: ['Když je na fotce velký čárový kód, aplikace rovnou ukáže výrobek. Tímhle se vrátíš k odhadu z fotky, třeba když je kód jen na krabičce vedle talíře.'],
  },
];

const MEAL = [
  {
    title: 'Změnit čas nebo den', also: 'kdy presunout snidane obed vecere',
    say: ['Klepni na *Změnit* vedle času. Jde tak napravit i to, že jídlo patří k obědu, a ne k večeři.'],
  },
  {
    name: 'Kolik z toho bylo', also: 'porce pulka polovina dvojita mnozstvi',
    say: ['Když z talíře něco zbylo nebo bylo přidáno. Vyber ½, 1, 1½ nebo 2 a všechno se hned přepočítá.'],
  },
  {
    title: 'Nesedí váha jedné věci', also: 'mnozstvi gramy vic min vetsi mensi posuvnik rizek priloha odhad',
    say: ['Klepni na ni v části *Z čeho se to skládá* a posuň posuvník, nebo napiš přesné číslo. Hned vidíš, co to udělá s jídlem i s limitem. Platí to po *Uložit*, i bez signálu.',
      'Energie, tuky a ostatní hodnoty se změní ve stejném poměru. Co se neví, zůstane neznámé. *Vrátit* pod tou věcí přinese původní váhu zpátky, ale jen v telefonu, ve kterém se měnila.'],
  },
  {
    name: 'Tuk navíc', also: 'olej maslo zalivka lzicka lzice pridat',
    say: ['Přidá olej, máslo nebo zálivku, o kterých odhad neví. *Lžička* je 5 g, *Lžíce* 10 g. Zbytek jídla se nezmění a tuk jde kdykoli odebrat.'],
  },
  {
    name: 'Nesedlo mi to', also: 'spatne bolest brisko potize zaludek zlucnik',
    say: ['Klepni, když po jídle nebylo dobře. Jak moc a za jak dlouho můžeš přidat, ale nemusíš. Přehled časem ukáže, co se před potížemi opakuje.'],
  },
  {
    title: 'Otázka u jídla', only: hasAi, also: 'upresneni odpoved preskocit',
    say: ['Někdy se odhad hodně liší podle jedné věci, třeba jestli byla omáčka se smetanou. Pak se aplikace zeptá. Odpověď hodnoty zpřesní, *Přeskočit* je nechá, jak jsou.'],
  },
  {
    name: 'Opravit', also: 'spatne nesedi zmenit upravit chyba',
    say: [(at) => (at.analyses ? 'Dole u jídla. Když je to něco jiného, začni poznámkou, jídlo se rozpozná znovu. Drobnost změníš větou nebo po položkách. Je tu i nový rozbor.' : 'Dole u jídla. Otevře složení, kde jde změnit položky, gramy i hodnoty.')],
  },
  {
    name: 'Opravit větou', only: hasAi, also: 'bylo to na masle veta oprava',
    say: ['Pro drobnou změnu. Napiš, co je jinak, třeba „bez omáčky“ nebo „rýže byla jen polovina“. Změní se jen to, co věta říká, a *Vrátit* opravu zruší. Když je to úplně jiné jídlo, použij radši *Přidat poznámku*.',
      'Váha těstovin, rýže, luštěnin, krup a kuskusu je i tady za sucha, pokud nepřipíšeš, že jsou uvařené.'],
  },
  {
    name: 'Upravit složení', only: hasAi, also: 'polozky gramy rucne odebrat pridat',
    say: ['Změníš jednotlivé položky, gramy a hodnoty. Součet se přepočítá hned, nový odhad se nedělá.'],
  },
  {
    name: 'Zkusit přesněji', only: hasAi, also: 'novy rozbor lepsi odhad znovu',
    say: [(at) => (at.thorough ? `Podívá se na totéž ještě jednou, ${at.thorough === 'model' ? 'obvykle silnějším modelem' : 'obvykle důkladněji'}. Může to trvat déle a stát víc a ubere to jeden rozbor z denního počtu.`
      : 'Zkusí totéž ještě jednou. Výsledek může být trochu jiný, přesnější být nemusí. Ubere to jeden rozbor z denního počtu.'),
      'U jídla je pod *Opravit* a *Nový rozbor*, u dotazu dole pod odpovědí. Nový rozbor nahradí i tvoje opravy, *Vrátit* je přinese zpátky.'],
  },
  {
    title: 'Stejné jídlo příště bez focení', also: 'kopie kopirovat zitra zbytek opakovat ulozit',
    say: ['*Zapsat znovu teď* zapíše totéž ještě jednou. *Zbylo na zítra* dá zbytek na zítřek. *Na jiné dny* ho zkopíruje i na víc dní najednou.',
      '*Mezi moje jídla* ho uloží jako recept nebo hotové jídlo na příště.'],
  },
  {
    name: 'Smazat záznam', also: 'odstranit zrusit jidlo',
    say: ['Smaže jídlo i s fotkou. Na dnešku je pak chvíli *Vrátit*, kdyby to byl omyl.'],
  },
];

const DAY = [
  {
    title: 'Velké číslo nahoře', also: 'zbyva tuku zbytek dne limit prouzek zluty snedeno',
    say: [(at) => (at.diet ? 'Kolik gramů tuku dnes ještě zbývá. Žlutý proužek pod ním je totéž nakreslené, jak ubývá.' : 'Kolik energie dnes už je v deníku, nebo kolik jí ještě zbývá, když je cílem zhubnout.'),
      (at) => at.diet && 'Počítá se s tím vyšším, opatrným odhadem. Když u některého jídla hodnoty chybí, nebo ho server nepřijal, stojí u čísla „nejvýš“.',
      (at) => at.diet && 'Vedle bývá „teď nejvýš“: kolik se ještě vejde do jídla, které je teď na řadě.'],
    to: ['#/', 'Otevřít dnešek'],
  },
  {
    title: 'Přehled snědeného', also: 'kalorie kcal kj kilojoule energie bilkoviny sacharidy cukry tuky vlaknina cil snedeno vic hodnoty zatim aspon',
    say: ['Nahoře na dnešku: velkým písmem energie v kcal i kJ a bílkoviny, pod nimi sacharidy, cukry, tuky a vláknina. S nastaveným cílem je u každé hodnoty kromě cukrů i cíl a proužek, kolik z něj už je. Klepnutím se rozbalí celá tabulka dne, *Míň* ji zase schová.',
      (at) => (at.diet ? 'U jídla je velkým číslem tuk, pod ním zbytek hodnot. Vedle názvu, třeba Oběd, je energie a tuk proti limitu na jedno jídlo.' : 'U jídla je velkým číslem energie, pod ním zbytek hodnot. Vedle názvu, třeba Oběd, je jeho energie dohromady.'),
      '„Aspoň“ a „zatím“ znamenají, že něco ještě nemá hodnoty nebo se nezapsalo a ve skutečnosti je to víc. „Neví se“ není nula.'],
  },
  {
    title: 'Slova u jídel v deníku', only: onDiet, also: 'barvy verdikt moc tuku na hrane nesetrne nejiste cervena',
    say: ['Po jídle už aplikace neradí, jen řekne, jaké bylo.',
      '*V pohodě*: tuk se vešel a nic proti jídlu nemluví.',
      '*Tuk se vejde*: tuk sedí, ale nikdo neřekl, jestli to nebylo smažené nebo ostré.',
      '*Na hraně*: tuk byl blízko limitu na jedno jídlo a možná i přes něj, nebo přes limit na den.',
      '*Moc tuku*: tuku bylo nejspíš víc než limit na jedno jídlo, i s tím, co už k němu bylo.',
      '*Nešetrné*: tuk se vejde, ale je to třeba smažené nebo ostré.',
      '*Nejisté*: část jídla nemá hodnoty, nebo můžou být špatně.',
      '*Samo v pohodě*: tohle samo je v pořádku, limit na jedno jídlo překročilo už to, co bylo před ním.'],
  },
  {
    title: 'Proužek dnů', also: 'kalendar vcera starsi historie sloupce',
    say: [(at) => (at.diet ? 'Posledních 28 dní. Sloupek ukazuje tuk, čárka přes něj je denní limit, červený den byl přes něj. Otazník znamená, že něco nemá hodnoty.' : 'Posledních 28 dní. Tečka znamená, že je ten den něco zapsané.'),
      'Klepnutím se den otevře a jde do něj i zapisovat. *Starší* otevře libovolné datum.'],
  },
  {
    name: 'Čeká na odeslání', also: 'bez signalu offline neodeslano internet',
    say: ['Jídla zapsaná bez signálu. Jsou bezpečně v telefonu a odešlou se samy, až aplikaci otevřeš se signálem.'],
  },
  {
    name: 'Nezapsalo se', also: 'chyba odmitnuto server',
    say: [(at) => `Něco server nepřijal a u jídla je napsané proč. Dokud ho neopravíš, nepočítá se, takže ${at.diet ? 've skutečnosti zbývá míň tuku' : 'součet dne je ve skutečnosti vyšší'}, než vidíš.`,
      'Klepni na *Upravit*, nebo na *Smazat*.'],
  },
  {
    name: 'Načtené kódy', also: 'rozdelane nedokoncene vyrobek',
    say: ['Výrobky, u kterých zbývá říct, kolik toho bylo. Do té doby se nepočítají.'],
  },
  {
    title: 'Je tu nová verze', also: 'aktualizace nacist',
    say: ['Klepni na *Načíst*, až nebudeš mít nic rozepsaného. Zápisy tím nezmizí.'],
  },
];

const BODY = [
  {
    name: 'Zapsat váhu', also: 'kila vazeni',
    say: [(at) => `Je pod ${menu(at)} i v Přehledu. Jeden den nic neznamená, důležitá je vyhlazená čára za delší dobu.`],
    to: ['#/overview/weight', 'Otevřít váhu'],
  },
  {
    name: 'Potíže', also: 'bolest nevolnost spatne po jidle feeling zlucnik',
    say: [(at) => `Je pod ${menu(at)}. Když ti není po jídle dobře a nevíš po čem, zapiš jen to. Jídlo jde přidat později.`,
      'Při silných potížích se ukáže, kdy nečekat a volat 155 nebo 112.'],
  },
  {
    name: 'Zapsat pas', also: 'obvod pasu metr miry',
    say: ['Nepovinné. Obvod pasu v centimetrech, v Přehledu pod váhou.'],
    to: ['#/overview', 'Otevřít přehled'],
  },
];

const OVERVIEW = [
  {
    name: 'Přehled', also: 'graf tyden mesic ctvrtleti ctvrt roku tri mesice statistika prumer kj kcal energie sacharidy cukry bilkoviny vlaknina sul nasycene procenta',
    say: ['Ikona sloupců nahoře na dnešku. Týden, měsíc nebo čtvrt roku na jednom místě: průměry na den, graf, váha a odkud byl tuk. V\u00a0grafu si vyber, kterou hodnotu chceš vidět, a\u00a0klepnutím do něj se ukáže jeden den.',
      '*Všechny hodnoty* přidají nasycené tuky, cukry a sůl. Starší zápisy je často nemají, průměr je pak jen z\u00a0dnů, které je znají, a\u00a0je u\u00a0něj, kolik jich je.',
      'Průměr je jen z dnů zapsaných celých a je u něj, kolik jich je. Dny s dírou by ho dělaly lepší, než byl. Ve *Čtvrt roku* je každý sloupec jeden týden.',
      '*Z čeho byla energie* je podíl tuku, sacharidů a\u00a0bílkovin. U\u00a0tuku je první číslo pravděpodobný odhad a\u00a0druhé horní, podle kterého se hlídá limit. Do 100\u00a0% se počítá to první. Rozmezí vedle platí pro zdravé dospělé a\u00a0je jen pro srovnání. Když hlídáš tuk, platí limit od lékaře.'],
    to: ['#/overview', 'Otevřít přehled'],
  },
  {
    name: 'Pestrost', also: 'skupiny potravin zelenina ovoce ryby lusteniny rostliny vitaminy mineraly opakuje jednotvarne',
    say: ['V\u00a0Přehledu dole, klepnutím se rozbalí. Které z\u00a09 skupin potravin byly v\u00a0celých zapsaných dnech a\u00a0kolik různých rostlin. Ukáže se od 5\u00a0celých dnů.',
      'Skupina se pozná z\u00a0názvu položky, AI se na to neptá. „V\u00a0názvech nic“ neznamená, žes to nejedl: název může být moc obecný nebo ho karta nezná. Můžeš ho u\u00a0jídla opravit.',
      'Je to odhad, neradí a\u00a0nehodnotí. Kolik vitamínů a\u00a0minerálů v\u00a0jídle bylo, z\u00a0toho nejde poznat, u\u00a0skupiny je jen to, co taková jídla obecně přinášejí.'],
    to: ['#/overview', 'Otevřít přehled'],
  },
  {
    name: 'Sedí cíl energie?', also: 'navrh jiny cil kalorie',
    say: ['Když zápisy a váha aspoň tři týdny ukazují něco jiného než cíl, aplikace navrhne jiný. Platí až po klepnutí na *Použít*.'],
  },
  {
    name: 'Co se opakuje před potížemi', also: 'patterns podezrele jidlo suroviny',
    say: ['Kolikrát které jídlo nebo surovina předcházely potížím za posledních 90 dní. Je to jen počet a může to být náhoda.'],
  },
  {
    name: 'Zpráva pro lékaře', also: 'tisk pdf doktor vytisknout',
    say: ['Tuk, váha a potíže za zvolené období na bílém papíře. Jde vytisknout nebo uložit do PDF. Sama se nikam neposílá.'],
    to: ['#/report', 'Otevřít zprávu'],
  },
];

const SETTINGS = [
  {
    title: 'Dát aplikaci na plochu', also: 'instalace instalovat nainstalovat ikona safari',
    say: ['V Safari klepni na Sdílet a potom na „Přidat na plochu“. Aplikace má pak vlastní ikonu a otevírá se na celou obrazovku.'],
  },
  {
    name: 'Hlídat tuk', also: 'dieta limit zlucnik na den na jidlo vypnout',
    say: ['Zapne a vypne dietu. Limit na jedno jídlo a na celý den nastav podle toho, co ti řekl lékař.'],
    to: ['#/settings', 'Otevřít nastavení'],
  },
  {
    name: 'Můj cíl', also: 'zhubnout pribrat drzet vaha kalorie energie zmenit cil',
    say: ['Zhubnout, držet váhu, nebo přibrat. Aplikace z toho spočítá energii na den. Tempo hubnutí je schválně pomalé.'],
    to: ['#/goal', 'Otevřít cíl'],
  },
  {
    name: 'Délka ruky (cm)', only: hasAi, also: 'meritko velikost porce',
    say: ['Nepovinné. Ruka na fotce je měřítko, podle kterého se odhadne velikost porce. Bez zadané délky se počítá s průměrnou, asi 19 cm. Vyplň ji, když máš ruku kratší nebo delší.'],
  },
  {
    name: 'Rychlý zápis z iPhonu', also: 'zkratky zkratka klic sdilet siri akcni tlacitko navod pripominka pripomenout upozorneni oznameni',
    say: ['Jídlo zapíšeš z fotoaparátu nebo ze Sdílet, aniž aplikaci otevřeš. Nastavuje se jednou v aplikaci Zkratky v iPhonu, postup je pod *Klíč a návod*.',
      'V návodu je i připomínka: večer nebo po obědě se telefon ozve, když oběd nebo večeře v deníku chybí. V den, kdy není zapsané nic, se neozve.',
      'Klíč umí zapsat jídlo nebo váhu, zeptat se a říct dnešní součet. Jednotlivá jídla s ním nikdo nepřečte.'],
    to: ['#/shortcuts', 'Otevřít klíč a návod'],
  },
  {
    name: 'Moje data', also: 'export csv json excel stahnout tabulka',
    say: ['Stáhneš si svoje zápisy jako tabulku. Není to záloha, fotky v ní nejsou.'],
  },
  {
    name: 'Přístup ke čtení', also: 'klic program pocitac token api stahnout fotky vsechno heslo',
    say: ['Klíč pro program na tvém počítači, který si má přečíst tvůj jídelníček: jídla, fotky, poznámky a co odhadla AI. Heslo mu dávat nemusíš.',
      'Váhu, pas, potíže ani profil s ním nepřečte a nic nezapíše. Kdo klíč má, přečte ale všechno ostatní, tak ho nikomu neposílej.',
      'Platí nejvýš 90 dní a zrušit ho jde kdykoli. Zruší ho i změna hesla.'],
    to: ['#/reading-keys', 'Otevřít klíč ke čtení'],
  },
  {
    name: 'Změnit heslo', only: (at) => at.google !== 'only', also: 'nove heslo',
    say: ['Je k tomu potřeba současné heslo. Změna odhlásí ostatní zařízení a zruší klíče pro Zkratky v iPhonu i ke čtení.'],
    to: ['#/settings/password', 'Otevřít změnu hesla'],
  },
  {
    name: 'Přihlášení přes Google', only: (at) => Boolean(at.google), also: 'ucet googlu',
    say: ['Místo hesla vybereš svůj účet Googlu. Google se dozví, že a kdy se přihlašuješ, ale nic o jídle.'],
    to: ['#/google', 'Otevřít připojení Googlu'],
  },
  {
    name: 'Druhý krok přihlášení', only: (at) => at.google !== 'only' || at.admin, also: 'kod zabezpeceni dvoufazove',
    say: ['Po hesle se aplikace zeptá ještě na kód z telefonu. Nepovinné, hodí se, když je aplikace dostupná z internetu.'],
    to: ['#/second-step', 'Otevřít druhý krok'],
  },
  {
    name: 'Odhlásit', also: 'ostatni zarizeni ztraceny telefon',
    say: ['Odhlásí tenhle telefon. *Odhlásit ostatní zařízení* odhlásí všechna ostatní, třeba ztracený telefon.'],
  },
  {
    name: 'Spravovat účty', only: (at) => at.admin, also: 'pridat ucet spravce zablokovat nove heslo',
    say: [(at) => `Jen pro správce. *Přidat účet* založí účet dalšímu člověku, *Zablokovat* ho hned odhlásí a zápisy nechá.${at.google === 'only' ? '' : ' *Nové heslo* pomůže tomu, kdo svoje zapomněl.'}`],
    to: ['#/accounts', 'Otevřít účty'],
  },
];

/** What a person wants to do, and the buttons for it. */
export const GROUPS = [
  { id: 'zapsat', title: 'Zapsat jídlo', items: WRITING },
  { id: 'zeptat', title: 'Zeptat se před jídlem', items: ASKING },
  { id: 'opakovat', title: 'Zapsat, co už jednou bylo', items: AGAIN },
  { id: 'vyrobek', title: 'Výrobek z obchodu', items: PRODUCTS },
  { id: 'jidlo', title: 'Upravit zapsané jídlo', items: MEAL },
  { id: 'den', title: 'Přečíst dnešek', items: DAY },
  { id: 'telo', title: 'Váha a potíže', items: BODY },
  { id: 'prehled', title: 'Podívat se zpátky', items: OVERVIEW },
  { id: 'nastaveni', title: 'Nastavit si to', items: SETTINGS },
];
