// How it works inside: where each thing comes from and what leaves the server.
// Written in the same way as buttons.js. Every sentence here is a promise, so
// it changes together with what the server sends: src/claude/prompt.rs,
// src/open_food_facts.rs, src/google.rs, and in the phone picture.js.

import { LARGE_PHOTO_DAYS, MORE_VALUES, SEARCHED_WORDS, seenByAdmin } from './added.js';
import { monthlyCosts } from './spending.js';

const analysesOf = (count) => `${count} ${count === 1 ? 'rozbor' : count > 1 && count < 5 ? 'rozbory' : 'rozborů'}`;

/**
 * Where things come from. `does` are the points under the words of `lead`,
 * `sent` is what is sent to it; `money`, `limit` and `offline` answer the same
 * three questions about each. `monthly` is for what costs money: how much, for `at`.
 */
export const SOURCES = [
  {
    id: 'ai', title: 'Umělá inteligence (AI)', only: (at) => at.analyses, also: 'claude anthropic odhad model robot cena utrata penize dolar',
    about: 'AI je program, který z obrázku nebo věty odhadne, co na nich je. Tady je to Claude od firmy Anthropic. Ptá se ho server, ne telefon, a hodnoty jsou vždycky odhad.',
    lead: 'Odhaduje',
    does: [
      'z fotky nebo popisu: co to je, kolik toho je a kolik to má energie, tuku, bílkovin, sacharidů a vlákniny',
      MORE_VALUES,
      (at) => at.diet && 'jestli je to smažené, smetanové, ostré, nadýmavé, z tučného masa nebo s alkoholem',
      'jídla z jídelního lístku, suroviny z receptu a čísla z tabulky na obalu',
      'co se změní, když jídlo opravíš větou',
    ],
    sent: [
      'zmenšená fotka (u jednoho jídla nejvýš čtyři) a tvoje poznámka, nebo text receptu',
      'délka ruky, když ji máš v Nastavení',
      (at) => at.diet && 'že má posoudit i to, co dietě vadí',
      'když odpovíš na otázku u jídla, tak ta otázka a odpověď',
      'u opravy větou jen ta věta a název a složení jídla, fotka ne',
    ],
    never: 'Nikdy se neposílá tvoje jméno, váha, cíl, potíže ani jiná jídla z deníku. Každý dotaz stojí sám za sebou. Anthropic poslané věci obvykle do 30 dní smaže, podle svých pravidel je ale může nechat i déle.',
    money: 'Ano, malá částka za každý rozbor. Platí ji ten, čí klíč server používá.', limit: 'Ubere jeden.', offline: 'Počká v telefonu a odešle se samo.',
    monthly: monthlyCosts,
  },
  {
    id: 'internet', title: 'Dotazy na internet', only: (at) => at.products || Boolean(at.google), also: 'open food facts http google web vyrobky carovy kod',
    about: 'Na některé věci se server zeptá jinde. Telefon sám mluví jen s tvým serverem.',
    lead: 'Zjistí odtud',
    does: [
      (at) => at.products && 'název a hodnoty výrobku z Open Food Facts. Je to veřejný seznam, který píšou dobrovolníci, takže výrobek může chybět nebo mít chybu',
      (at) => at.google && 'kdo se přihlašuje, když použiješ účet Googlu. Kvůli tomu telefon otevře stránku Googlu',
    ],
    sent: [
      (at) => at.products && 'po načtení nebo opsání kódu jdou do Open Food Facts jeho číslice',
      (at) => at.products && SEARCHED_WORDS,
      (at) => at.products && 'pokaždé se přidá název a verze aplikace, nikdy ne to, kdo se ptá',
      (at) => at.google && 'Google se dozví, že a kdy se přihlašuješ do téhle aplikace. O jídle nic. Aplikace si od něj nechá číslo účtu a e-mail',
    ],
    never: (at) => at.products && 'Výrobek podle kódu si server zapamatuje pro všechny a znovu se zeptá obvykle až za 30 dní, u neznámých a nejistých dřív.',
    money: 'Zdarma.', limit: 'Neubírá.', offline: (at) => (at.products ? 'Nefunguje. Načtený kód počká v telefonu.' : 'Nefunguje.'),
  },
  {
    id: 'databaze', title: 'Vlastní databáze serveru', also: 'databaze ulozeno sqlite',
    about: 'Soubor na serveru, kde aplikace běží. Je v něm všechno, co je zapsané.',
    lead: 'Je v něm',
    does: [
      'deník, fotky, váha, potíže, recepty a tvoje jídla',
      'vlastní potraviny a opravy, které si aplikace pamatuje',
      (at) => at.products && 'výrobky, které už někdo načetl',
    ],
    money: 'Zdarma.', limit: 'Neubírá.', offline: 'Je vidět poslední známý stav.',
  },
  {
    id: 'telefon', title: 'Telefon sám', also: 'fotka zmenseni gps misto carovy kod offline zakladni potraviny seznam usda',
    about: 'Tohle udělá aplikace přímo v telefonu, nikoho se na to neptá.',
    lead: 'Co zvládne',
    does: [
      'zmenší fotku a odstraní z ní údaje o místě a telefonu',
      'přečte čárový kód',
      'u fotky z galerie zjistí, kdy vznikla, a nabídne ten čas',
      'drží jídla zapsaná bez signálu, dokud je server nepotvrdí',
      'zná základní potraviny, jejich seznam je součástí aplikace. Hodnoty jsou z veřejných tabulek amerického ministerstva zemědělství (USDA)',
    ],
    money: 'Zdarma.', limit: 'Neubírá.', offline: 'Funguje.',
  },
  {
    id: 'pocty', title: 'Obyčejné počítání', also: 'soucet vypocet verdikt vzorec trend vahy cil',
    about: 'Sčítání, odčítání a porovnání s limitem. Žádná AI, ze stejných čísel vyjde vždycky totéž.',
    lead: 'Aplikace takhle spočítá',
    does: [
      (at) => (at.diet ? 'součty jídla a dne a kolik tuku zbývá' : 'součty jídla a dne'),
      (at) => at.diet && 'slova *V pohodě*, *Opatrně* a *Radši ne* a jaká část jídla se vejde',
      'co ti nabídne *Co si dát*',
      'vyhlazená čára váhy a cíl energie',
    ],
    money: 'Zdarma.', limit: 'Neubírá.', offline: (at) => (at.diet ? 'Součty ano, slova u jídla většinou až se signálem.' : 'Součty ano.'),
  },
];

/** What people ask about it. */
export const ANSWERS = [
  {
    title: 'Proč se odhad může splést', only: (at) => at.analyses, also: 'nepresny spatne chyba opatrny tuk olej',
    say: ['Z fotky není vidět olej na pánvi, máslo v kaši ani co je pod omáčkou. Velikost porce se jen odhaduje.',
      'Proto má tuk dvě čísla: pravděpodobné a vyšší, opatrné. Do součtu dne jde to vyšší, takže aplikace spíš řekne, že zbývá míň, než je pravda.',
      'U hodně tučných jídel to ale nestačí, odhad tam bývá nižší než skutečnost. Při zkoušce na několika jídlech nad 30 g tuku chyběla výchozímu modelu v průměru asi čtvrtina.',
      (at) => at.thorough === 'model' && 'Silnější model, jaký používá *Zkusit přesněji*, se v té zkoušce pletl míň.',
      'Víš, z čeho jídlo bylo? Napiš to do poznámky nebo použij *Opravit*.'],
  },
  {
    title: 'Kolik rozborů je na den', only: (at) => at.analyses, also: 'limit vycerpany pocet dotazu ai',
    say: [(at) => `Teď ${analysesOf(at.limit)} na den.`,
      'Jeden ubere každé jídlo z fotky nebo popisu, i když má víc fotek, *Můžu tohle?*, oprava větou, odpověď na otázku, recept i tabulka z obalu.',
      'Další ubere *Zkusit přesněji*, *Zkusit znovu* a poznámka přidaná nebo změněná, až když rozbor začal: jídlo se podle ní rozpozná znovu. Počítá se i ten, který se nepovedl.',
      'Nic neubere čárový kód, *Znovu*, *Zapsat ručně*, změna porce, *Tuk navíc* ani *Dám si tohle*.',
      'Když dojdou, jídlo v deníku zůstane bez hodnot. Rozbor jde spustit druhý den, nebo hodnoty zapíšeš ručně.',
      'Ten, kdo aplikaci provozuje, může mít i měsíční limit útraty. Když se vyčerpá, rozbory nejdou nikomu, dokud se neuvolní.'],
  },
  {
    title: 'Proč nejde fotit', only: (at) => at.isOff, also: 'vyfotit vypnute ai limit fotky',
    say: ['Rozbory přes AI má tvůj účet vypnuté, zapnout je může správce.',
      'Jídlo jde dál zapsat ručně, čárovým kódem, přes *Hledat* a z toho, co už v deníku bylo.'],
  },
  {
    title: 'Co funguje bez signálu', also: 'offline internet letadlo chata sklep',
    say: [(at) => `Zapsat jídlo${at.analyses ? ', položit dotaz' : ''}, načíst kód, zapsat váhu a potíže${at.analyses ? ', opravit jídlo větou' : ''}, změnit množství jedné věci v jídle a přidat tuk navíc. Všechno počká v telefonu a odešle se, až aplikaci otevřeš se signálem.`,
      'Je vidět i poslední známý dnešek a přehled. Změna porce nebo složení na signál počkat musí, to aplikace řekne.'],
  },
  {
    title: 'Kde jsou moje data', also: 'soukromi server ulozeni cloud',
    say: ['Na serveru, kde aplikace běží, a kousek v tvém telefonu: poslední dny a to, co se ještě neodeslalo.',
      'Když si v Nastavení vytvoříš *Přístup ke čtení*, přečte tvoje jídla a fotky i program, kterému ten klíč dáš.',
      (at) => (at.analyses || at.products || at.google ? 'Ze serveru odchází jen to, co je napsané výš u dotazů ven. Žádná reklama ani měření tu není.' : 'Ze serveru nic neodchází. Žádná reklama ani měření tu není.')],
  },
  {
    title: 'Jak dlouho zůstanou fotky', also: 'smazat fotka mazani 30 90 dni',
    say: [`Velká fotka jídla ${LARGE_PHOTO_DAYS} dní, pak zůstane jen malý náhled. Hodnoty v deníku zůstávají. V zálohách serveru můžou být fotky i déle.`,
      (at) => at.analyses && 'Dotazy *Můžu tohle?* i s fotkou a nedokončené recepty a tabulky se smažou po 30 dnech.'],
  },
  {
    title: 'Co vidí správce', also: 'soukromi admin manzel kdo vidi muj denik',
    say: ['Tvůj deník, fotky, váhu ani potíže aplikace nikomu jinému neukazuje, ani správci.',
      (at) => `Správce vidí jména účtů${at.google ? ' a e-maily připojené přes Google' : ''}. ${seenByAdmin(at)}`,
      (at) => `Správce ale může účtu nastavit ${[at.google !== 'only' && 'nové heslo', at.google && 'přihlášení přes Google'].filter(Boolean).join(' nebo ')} a pak se do něj dostat. Zapisuj sem jen to, co mu můžeš svěřit.`,
      'Kdo se stará o samotný server, dostane se i k souboru s databází.'],
  },
  {
    title: 'Zapomenuté heslo', also: 'zapomnel jsem nevim neznam ztracene nejde se prihlasit obnovit',
    say: [(at) => (at.google === 'only' ? 'Aplikace tu žádné heslo nemá, přihlašuje se účtem Googlu. S heslem k němu pomůže Google, jiný účet Googlu ti může nastavit správce.'
      : 'Nové ti nastaví správce. Všechna zařízení se tím odhlásí, klíče pro Zkratky v iPhonu a ke čtení se zruší a druhý krok přihlášení se vypne.'),
      (at) => at.google === 'also' && 'Když máš připojený účet Googlu, přihlásíš se i bez hesla. Nové heslo od správce ho ale odpojí.',
      (at) => at.admin && at.google !== 'only' && 'Heslo správce nastaví jiný správce, nebo příkazem ten, kdo se stará o server.'],
  },
  {
    title: 'Jak smazat účet', also: 'smazani zrusit ucet odstranit skoncit konec',
    say: ['V aplikaci to nejde, ani správci. Ten může účet jen zablokovat: hned se odhlásí, znovu se nepřihlásí a zápisy na serveru zůstanou.',
      'Smazat jde každý zápis zvlášť. Svoje zápisy si můžeš předtím stáhnout, tlačítka jsou v Nastavení u *Moje data*.'],
  },
  {
    title: 'Je to rada lékaře?', also: 'zdravi doktor lekar diagnoza',
    say: ['Ne. Je to pomůcka na zapisování a počítání, lékaře nenahrazuje. Když říká něco jiného než on, platí lékař.',
      'Při náhlé prudké bolesti, horečce nebo zimnici, a když ti žloutne kůže nebo oči, nečekej na aplikaci a volej 155 nebo 112. Když bolest trvá déle než půl hodiny, jdi hned k lékaři.'],
  },
];
