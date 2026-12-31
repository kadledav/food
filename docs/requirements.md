# food: zadání první verze

Self-hosted jídelníček pro několik lidí. Jídlo se zapisuje hlavně tak, že ho
člověk vyfotí; hodnoty odhadne Claude a člověk je potvrdí nebo opraví.
Repozitář je veřejný: žádná osobní data, adresy ani hesla, ukázky jen vymyšlené.

## Účty (U)

- U1 Přihlášení jménem a heslem, zařízení zůstává přihlášené. Bez veřejné registrace.
- U2 Prvního správce založí jednorázový kód, který aplikace při prázdné databázi vypíše do logu.
- U3 Správce zakládá účty, nastavuje nové heslo, blokuje a odblokuje. Poslední aktivní správce se nedá zablokovat ani zbavit role. Nového správce a nové heslo cizímu účtu potvrdí svým heslem (a kódem, má-li druhý krok), odemčený telefon na to nestačí. Totéž chce, když správce (i sám sebe) blokuje, odblokuje nebo zbavuje role; obyčejný účet zablokuje hned. V Účtech je u správců vidět, kdo má druhý krok. Založení účtu, blokování, role a zapnutí, vypnutí i nové kódy druhého kroku jsou v logu se jmény, bez e-mailů a kódů. V režimu jen s Googlem to platí, jen když má druhý krok: samotná cesta přes Google odemčený telefon neodhalí (viz G4, G10 a Návrh 5).
- U4 Každý si mění vlastní heslo, správce taky jen se znalostí toho současného. Nové má aspoň 12 znaků a není to jméno ani běžné heslo, dřívější kratší platí dál. Změna, reset i zablokování odhlásí ostatní zařízení toho účtu a zruší jeho klíče pro Zkratky (K1) a ke čtení (C1). Ostatní zařízení jde v Nastavení odhlásit i samo, klíče přitom zůstanou, pokud člověk nezapne, ať se zruší taky.
- U5 Jídelníček, fotky, váhu, profil a export ukazuje aplikace jen vlastníkovi, správci ne. Ten vidí jen čísla z U7, a každý vidí ta svoje. Může ale účtu nastavit nové přihlášení, a tak se do něj dostat; stránka „Spotřeba AI“ to říká.
- U6 Kdo chce, zapne si druhý krok přihlášení: po správném hesle šestimístný kód z aplikace v telefonu (TOTP), každý platí jednou. Výchozí je vypnuto. Zapne se až po prvním správném kódu, k němu osm záložních kódů na jedno použití. Zařízení, které jednou prošlo, se dál neptá. Dokud nikdo nepotvrdí, že záložní kódy má, aplikace chce nové. Rozdělané zapnutí končí po 15 minutách a změnou hesla. Vypnutí a nové záložní kódy chtějí heslo i kód. Nastavení ukazuje, odkdy je zapnutý, a co dělat, když ho zapnul někdo jiný. Po přihlášení záložním kódem aplikace jednou připomene, že ztracený telefon odhlásí změna hesla, s odkazem na ni. Jinak ho vypne jen jiný správce novým heslem nebo příkaz na serveru.
- U7 Spotřeba AI: každá odpověď modelu se zapíše ve chvíli, kdy přijde, s počtem tokenů a cenou podle ceníku v aplikaci (`src/price.rs`), i odmítnutá a nepoužitelná, protože se platí taky. Pokus bez odpovědi se jen počítá jako nepovedený. Smazání jídla ani dotazu na tom nic nemění. Zapisují se jen čísla, bez textu, názvu a fotky, a drží se 24 celých měsíců a ten současný. Každý vidí v Nastavení svou spotřebu dnes proti limitu, za týden a za měsíc, a týdny a měsíce zpátky. Správce vidí v Účtech u každého poslední den, kdy aplikaci použil, kolik dní a jídel si zapsal, kolik měl rozborů, kolik se jich nepovedlo a kolik stály, a jedním řádkem velikost databáze a fotek. Nikdy co kdo jedl, na co se ptal, co váží nebo jak se cítí, ani časy jednotlivých jídel. Stránka „Spotřeba AI“ to člověku říká. Cena je odhad, přesně ji zná Claude Console; u neznámého modelu je součet „aspoň“. Týden je od pondělí do neděle v pásmu aplikace. Do exportu vlastní spotřeba nepatří.
- U8 Denní limit rozborů jde v Účtech nastavit každému účtu zvlášť, 0 až 200, jen správce a s platností hned i pro dnešek. Prázdné je výchozí hodnota serveru. S nulou účet AI nepoužívá: zapisuje ručně, kódem, hledáním a z vlastních jídel, a tlačítka pro fotku to řeknou rovnou. Nula zastaví i rozbory, které teprve čekají; nižší limit nad nulou nechá doběhnout, co už bylo přijaté. Heslo to nechce: nikoho to nepustí dovnitř, nic se tím neztratí a strop drží útratu.
- U9 Který model co počítá, volí správce v Účtech každému účtu zvlášť, s platností od dalšího rozboru: „Nejlevnější“ (běžný model na všechno, i na „Zkusit přesněji“), „Levný“ (výchozí, „Zkusit přesněji“ dělá přesnější model) nebo „Vlastní“, model a úsilí pro každý druh rozboru; u každého píše čekanou cenu za fotku a kolikrát je dražší než „Levný“. Nabízí schválně jen tři modely, Haiku 5.5, Sonnet 5.6 a Opus 5.6 (ceník zná i další, `FOOD_MODEL` může být kterýkoli), a úsilí malé, střední a velké: s vyšším by odpověď nestihla časový limit, a přitom by se zaplatila. Dražší předvolba není schválně. Když uložený model z nabídky zmizí, platí „Levný“ a správce to vidí. Uživatel vidí jen jméno volby. Rozhoduje `src/models.rs`.

## Zápis jídla (Z)

- Z1 Fotka z telefonu (foťák nebo galerie), zmenšená už v telefonu na 1280 px a zbavená metadat, k ní nepovinná poznámka o jedné až dvou větách. Poznámka přidaná nebo změněná až po rozboru jídlo rozpozná znovu z fotky (u jídla z textu z nového textu) a výsledek nahradí to, co bylo nalezené, protože špatně poznané jídlo by oprava jen doplnila. O tom, co jídlo je, platí poznámka víc než fotka. Hodnoty, které už člověk změnil (ručně, větou, porcí, přijatým návrhem, tukem navíc), poznámka jen opraví, ať se o nic nepřijde bez řečení; ve stejném okně je k tomu „Rozpoznat znovu“, které začne od začátku. Bez velké fotky zůstává oprava. Obojí jde vzít jednou zpátky, stojí jeden rozbor z denního limitu, a když se nepovede, platí původní hodnoty. Když je limit vyčerpaný, aplikace to řekne a poznámka zůstane v telefonu. Aplikace vždy pošle to, co okno slíbilo, a server udělá to, nebo jen opravu, nikdy naopak: slova napsaná jako doplnění se nestanou celým popisem jídla. „Vrátit“ vrátí i původní poznámku nebo text. Stejná slova napsaná podruhé jsou nový pokus, opakovaný požadavek se pozná jen podle klíče. U jídel starších než tahle verze, kde není jisté, že je člověk nezměnil, okno řekne, že se nahradí i jeho úpravy, jestli tu nějaké jsou. Rozhoduje server na jednom místě (`src/store/notes.rs`). Poznámka je u jídla hned po zapsání a na jeho vlastní obrazovce u kteréhokoli dne: dokud jsou hodnoty od modelu, je tam první („Není to ono?“) a je první i v „Opravit“, kde je „Opravit větou“ až pod ní pro drobnou změnu. U hodnot, které už člověk změnil, by dělala totéž co věta, proto tam zůstává jen „Opravit“. Obrazovka jídla ukáže i poznámku, která čeká v telefonu nebo ji server odmítl, a po nepovedeném rozboru jde stejný zkusit znovu jedním klepnutím. Váha, kterou člověk napíše u těstovin, rýže, luštěnin, krup nebo kuskusu, je za sucha, jak se váží před vařením, pokud nenapíše, že je uvařené; u jídla je pak váha po uvaření. Platí to i pro jídlo z textu a „Můžu tohle?“.
- Z2 Totéž jen textem, bez fotky („dva rohlíky s máslem“).
- Z3 Výsledek: položky s názvem, gramy, energií, bílkovinami, sacharidy, tuky a vlákninou, u tuku i horní odhad. Nasycené tuky, cukry a sůl jen když jsou známé (M8). Uložený záznam je hned v jídelníčku, opravuje se jedním klepnutím.
- Z4 Rozbor běží na serveru na pozadí. Zamčený telefon, výpadek sítě ani restart serveru nesmí jídlo ztratit ani poslat dvakrát.
- Z5 Nejvýš jedna doplňující otázka, jen když odpověď výrazně změní výsledek. Dá se přeskočit a záznam platí i bez odpovědi.
- Z6 „Zkusit přesněji“ pošle stejný vstup modelu, který je pro to účtu nastavený (U9), obvykle silnějšímu. Důkladnější rozbor slibuje, jen když je to silnější model, nebo stejný s větším úsilím; jinak řekne, že přesnější být nemusí. Stránka se dozví jen to, ne který model to je.
- Z7 Fotka obalu s tabulkou hodnot: hodnoty se přečtou a výrobek se nabídne k uložení mezi vlastní potraviny. U načteného čárového kódu se po vyfocení tabulky přečtené hodnoty jen jednou zkontrolují a jedním klepnutím se výrobek uloží i zapíše. Tuk je v tabulce největší a telefon hned řekne, co proti jídlu mluví; na smažené, smetanové a podobné se neptá jen u pár druhů, kde je to jasné (džem, med, limonáda, solené brambůrky). Hodnoty z obalu jde uložit i bez signálu, odešlou se samy před jídlem, které na nich závisí.
- Z8 Každý rozbor je samostatný dotaz s čistým kontextem. Neposílá se jméno, profil ani historie, jen fotka, poznámka, případná délka ruky a to, zda se hodnotí dieta. S odpovědí na doplňující otázku jde i ta otázka, s opravou větou místo fotky a poznámky název a složení jídla.
- Z9 Ruka jako měřítko: ruka na fotce slouží k odhadu velikosti porce vždy. V profilu je nepovinná délka ruky v cm, bez ní se počítá s průměrnou, asi 19 cm.
- Z10 Ručně: vlastní potraviny (hodnoty na 100 g), naposledy použité, kopie dřívějšího jídla.
- Z11 Záznam má den, čas a druh jídla. Ten se předvyplní podle hodiny, čas u fotky podle okamžiku odeslání.
- Z12 Záznam nese vlastní kopii hodnot, pozdější změna potraviny historii nemění.
- Z13 Základní potraviny: vestavěný seznam běžných potravin s hodnotami z USDA FoodData Central ([zakladni-potraviny.md](zakladni-potraviny.md)). Hledá se v něm bez diakritiky a s jakoukoli koncovkou, i bez signálu. Vlastní potraviny a výrobky jsou první, vlastní potravina stejného názvu má přednost. U jídla je vidět, odkud hodnoty jsou. Seznam u většiny z nich ví i to, jestli jsou smažené, tučné nebo smetanové, takže se na to nikdo neptá.
- Z14 Na kusy: u základních potravin, jejichž obvyklá porce je jeden celý kus se známou váhou (rohlík, vejce, jablko), jde při skládání jídla napsat počet kusů místo gramů, i půlky. Gramy jsou vidět pořád, ukládají se jen ony, a kdo napíše gramy, tomu platí gramy. Mléko, rýže, maso ani krajíc chleba se na kusy nenabízejí.

## Dotaz před jídlem (Q)

- Q1 Režim „Můžu tohle?“: fotka jídla, jídelního lístku nebo obalu, případně jen text. Vrátí, co to obsahuje, odhad hodnot a vhodnost podle diety s krátkým důvodem. Do jídelníčku se nic nezapíše a do denních součtů se to nepočítá. Fotka odchází hned, bez formuláře; poznámku jde dodat u odpovědi. Čárový kód přes velkou část fotky odpoví rovnou výrobkem bez rozboru, u malého se aplikace nejdřív zeptá.
- Q2 U jídelního lístku vyhodnotí každé rozpoznané jídlo zvlášť a seřadí je od nejvhodnějšího. Vhodnost počítá stejný modul jako u zápisu, včetně tuku, který dnes ještě zbývá.
- Q3 U jídla může přidat jednu radu, jak ho upravit („bez omáčky“, „dušené místo smaženého“).
- Q4 „Dám si tohle“ zapíše vybrané jídlo do jídelníčku bez dalšího volání modelu.
- Q5 Bez zapnuté diety ukáže obsah a hodnoty, jen bez stupně vhodnosti.
- Q6 Dotaz se počítá do denního limitu rozborů, platí pro něj Z4 a Z8. Zůstává v soukromé historii 30 dní, pak se smaže i s fotkou.

## Přehled (P)

- P1 Den: energie, bílkoviny, sacharidy, tuky a vláknina proti cíli, jídla v pořadí času. Pod jídly je sbalená celá tabulka dne (M8).
- P2 Cíl z výšky, váhy, roku narození, pohlaví, aktivity a záměru, ručně přepsatelný.
- P3 Zápis váhy a graf.
- P4 Týden, měsíc a čtvrt roku: nahoře tabulka průměrů na den jako na obalu, u hodnot s cílem nebo limitem stojí vedle. Hned je vidět energie (kJ i kcal), tuky, sacharidy, vláknina a bílkoviny, po klepnutí i nasycené tuky, cukry a sůl. Pod ní jeden graf po dnech, čtvrt roku po týdnech (13 sloupců po sedmi dnech), a člověk si vybere, kterou z osmi hodnot ukazuje. Začíná tukem, bez hlídání tuku energií. Barvu má jen tuk přes limit, cíl není limit. Váha je za stejné dny.
  - Nasycené tuky, cukry a sůl starší zápisy často nemají. Průměr je proto jen z celých dnů, kde je zná většina jídla (nasycené podle aspoň 80 % tuku, cukry podle 80 % sacharidů, sůl podle 80 % energie), a řekne se, kolik jich je. Pod tři takové dny je „neví se“ a řekne se proč: hodnota chybí u velké části jídla, nebo ji známe jen u jednoho nebo dvou celých dnů. V grafu má takový den mezeru. Když hodnota chybí jen u něčeho, je průměr „aspoň“.
  - Pro týden, měsíc i čtvrt roku platí totéž: průměr je jen z celých dnů a vždycky je u něj, na kolika dnech stojí. Den bez zápisu nebo neúplný ho nesmí vylepšit. Pod tři celé dny se průměr neříká. Ve čtvrt roce má pak sloupec týdne otazník a slovy se řekne jen to, co ty jeden nebo dva dny měly. Bez celého dne sloupec chybí. Celý je den, kde jsou aspoň dvě hlavní jídla a všechno má hodnoty.
  - Tuk v grafu a v jeho slovech je s dietou horní odhad, a kde se liší od pravděpodobného, stojí u něj „až“ („až 64 z 50 g tuku“).
  - Když je několik dní po sobě zapsáno málo jídla (L4), stojí upozornění první a průměry celých dnů pod ním.
  - Po aktualizaci bez signálu ukáže přehled, co má telefon uložené ze starší verze. Podíly energie a nasycené tuky, cukry a sůl v tom nejsou, tak se nenabízejí, dokud se přehled nenačte znovu.
  - Dny přes limit se počítají i z neúplných dnů, a dokud nějaké neúplné jsou, píše se u nich „nejméně“. Že se do limitu vešel každý zapsaný den, se řekne, jen když jsou všechny zapsané dny celé.
  - Neúplný den, který je přes limit už podle zapsaného, je vidět i ve zprávě pro lékaře a ohlédnutí za týdnem pak o tuku neřekne nic pochvalného.
  - Že energie byla v cíli, se neřekne, když je některý neúplný den nad cílem už podle zapsaného.
  - Že bylo tuku míň než týden předtím, se řekne, jen když mají oba týdny aspoň tři celé dny a žádný zapsaný den není neúplný. Jinak se o tom mlčí.
- P5 Export vlastních dat za období: CSV pro Excel (den, čas, jídlo, položky, hodnoty) a JSON. Nové sloupce přibývají jen na konci.
- P6 „Posledních 7 dní“ a „Ohlédnutí za minulým týdnem“ mají u sebe data se dny v týdnu, aby se nepletly: první končí včerejškem, druhé je vždycky od pondělí do neděle.
- P7 Co se opakuje před potížemi, je pod váhou, když něco vyčnívá, a vede tam řádek nahoře. Jinak je to až dole.

## Šetřící (nízkotučná) dieta (D)

- D1 Volitelná pro každého zvlášť. Limit tuku na jídlo a na den, předvyplněný orientační hodnotou s výzvou upravit ho podle lékaře.
- D2 U každého jídla stupeň v pohodě / opatrně / radši ne a krátký důvod. Stupeň počítá aplikace z tuku a z příznaků, které vrátí rozbor (smažené, tučné maso, smetana, alkohol, ostré, nadýmavé). Limit na jídlo platí pro celé jídlo: k tuku se přičte i to, co už ten den bylo u stejného jídla (polévka před hlavním chodem). Jídlo s nejvýš 1 g tuku (jablko, čaj) se posuzuje jen samo, součet jídla ani dne mu stupeň nezhorší.
- D3 „Radši ne“ už podle pravděpodobného tuku nad limitem, „opatrně“ podle horního odhadu nebo příznaku. Neznámé příznaky nesmí vyjít jako „v pohodě“.
- D4 Zbývající tuk na dnešek je vidět na hlavní obrazovce.
- D6 U jídla nad limit aplikace řekne, jaká část porce se vejde („do limitu asi půlka“), podle limitu na jídlo a zbytku dne.
- D5 Aplikace nikde netvrdí, že nahrazuje lékaře.
- D7 Olej, máslo nebo zálivka, o kterých rozbor neví, jdou k zapsanému jídlu přidat v řádku „Tuk navíc“ (olej, máslo, zálivka), který je zavřený, dokud na něj neklepneš: lžička 5 g, lžíce 10 g nebo jiné množství, vždycky v celé porci. Je to vlastní položka navíc, co spočítal rozbor, se nemění. Jde změnit i odebrat, a to i bez signálu. Nevolá se model, součet i zbytek dne se přepočtou hned, stupeň řekne server.
- D8 Platí pro celou porci a mění se s ní. Neztratí ho nový rozbor ani oprava větou, která o něm nemluví. Když ale oprava přinese další tuk („bylo to na másle“), aplikace u jídla řekne „Tuk navíc 10 g zůstal. Odebrat?“ a jedno klepnutí ho odebere, sama nic nemění. Nepatří do zapamatovaných oprav, do nedávných položek ani mezi suroviny, které se opakují před potížemi; do součtů a exportu ano. Ve vlastním jídle a v receptu je to obyčejná surovina.
- D9 Je to nepovinné. Při zápisu se na to aplikace neptá. Tuk, který na fotce není vidět, počítá rozbor sám do opatrného horního odhadu.
- D10 Při ručním skládání, zápisu výrobku do jídla a úpravě jídla je už před uložením na konci formuláře napsané, že je v jídle víc tuku než limit na jídlo (i s tím, co už u stejného jídla bylo), nebo víc, než ten den zbývá. Říká to stejnou větou, jakou má jídlo po uložení v jídelníčku, a podle dne, do kterého se zapisuje. Upravované jídlo se nepočítá dvakrát. Když bylo jídlo přes limit už předtím a tohle za to nemůže, píše se totéž co v jídelníčku („Samo v pohodě… Večeře ale už předtím byla přes limit“) a u tlačítka nic. U jídla z dřívější části dne se počítá i to, co se jedlo až po něm, takže formulář může varovat i tam, kde jídelníček ne. Krátké „Tuk je nad limitem“ stojí i u tlačítka Uložit, aby ho neschovala klávesnice, a zůstane tam i s velkým písmem. Formulář na den nečeká: než server řekne, co už ten den bylo, píše se to, co je jisté z jídla samotného a z toho, co ví telefon. Pak se den hlídá stejně často jako jinde, takže se varování změní i po odhadu, který mezitím doběhl. Je to jen varování: nic neblokuje, nepotvrzuje se a aplikace nikdy neříká, že se jídlo vejde. Když se něco neví nebo je dieta vypnutá, nenapíše nic; co je nad limitem už ze známé části, to řekne. Kde se jídlo jen připravuje (recept, vlastní jídlo), se neukazuje.

## Obrazovky (O)

- O1 Tuk první: nahoře velké „zbývá X g tuku“ v gramech, energie a ostatní až pod tím. Jídla dne mají v hlavičce součet tuku proti limitu na jídlo.
- O2 Dopad jídla: u „Můžu tohle?“ i u výsledku rozboru „tímhle X g tuku, pak dnes zbývá Y g“.
- O3 Z otevření aplikace k foťáku jedno klepnutí. Po vyfocení je jídlo hned v deníku, i když rozbor ještě běží.
- O4 Rychlá změna porce: ½, 1, 1½, 2 a gramy, hodnoty se hned přepočtou.
- O5 Opakované jídlo nejvýš na dvě klepnutí bez volání modelu: nedávná a často zapisovaná jídla, kopie na jiný den.
- O6 Neznámý tuk není nula: v součtu je vidět, že něco chybí.
- O7 Proužek posledních dnů s barvou podle tuku, klepnutím se přepne den.
- O8 „Odkud byl tuk“: za týden a měsíc jídla, která ho přinesla nejvíc.
- O9 Bez odznaků, upoutávek a kroků navíc. Nová funkce nesmí prodloužit zápis jídla.

## Štíhlá linie (L)

Druhý cíl vedle tuku, zapíná se záměrem „zhubnout“. Tuk zůstává na obrazovce první.

- L1 Tempo si člověk vybere: 0,25 nebo 0,5 kg týdně (výchozí 0,25), rychlejší aplikace nenabízí. Energie nikdy neklesne pod bezpečné minimum a tuk se kvůli hubnutí nesnižuje pod nejnižší rozumné množství.
- L2 Váha jako trend: vyhlazená křivka a změna za týden, ne skok ze dne na den. Cílová váha a odhad, kdy na ni člověk dojde, jako rozmezí.
- L3 Na obrazovce dne je hned pod tukem „zbývá X kcal“. „Můžu tohle?“ řekne i dopad na energii.
- L4 Týdenní bilance: vydatnější den se posuzuje v rámci týdne, aplikace nekárá a nevyzývá k hladovění. Příliš málo jídla několik dní po sobě připomene. Když je z celých dnů jisté, že jídla málo bylo, vybídne dopřát si víc. Den nad limitem tuku tuhle radu nikdy nebere, jen pak zní na něco netučného. U neúplných dnů řekne jen to, že se možná něco nezapsalo, a jestli ne, že je to málo.
- L5 Dost bílkovin a vlákniny: při hubnutí vyšší cíl bílkovin podle váhy.
- L6 „Co si dát“: z vlastních častých jídel ta, která se dnes vejdou do tuku i energie. U těch, která se nevejdou, řekne proč: limit na jídlo, tuk zbývající na den, nebo energie. Bez volání modelu.
- L7 Skutečná potřeba energie: po třech týdnech zápisů a vážení aplikace navrhne upravený cíl podle toho, co se s váhou opravdu děje. Změnu potvrzuje člověk.
- L8 Týdenní shrnutí: kolik dní se vešlo do tuku a energie, trend váhy, odkud byl tuk a jedna konkrétní výměna.
- L9 Potíže po jídle: jedním klepnutím „nesedlo mi to“. Po čase je vidět, která jídla se opakují, a je to i v exportu pro lékaře. U potíží zapsaných zvlášť nemusí člověk říkat, po čem byly: bez volby se uloží, že to neví, a jídlo jde doplnit později. Když už jídlo potíže má, zůstanou ty silnější a poznámky obou; když mezitím jídlo zmizelo, zůstanou potíže tak, jak byly. Vybrané jídlo se změnou času neztratí, a když k němu nesedí, formulář to řekne.
- L10 Přehled ukáže za týden, měsíc a čtvrt roku průměr vlákniny a bílkovin proti cíli (mezi ostatními průměry, P4) a jídla, která vlákniny přinesla nejvíc. Počítají se jen celé zapsané dny. Když některý výrobek vlákninu neuvádí, průměr je „aspoň“ a aplikace řekne proč.
- L11 Vedle toho pravidelnost, obojí v přehledu sbalené do jednoho řádku: kolik dní mělo zapsanou snídani, obvyklá délka noci bez jídla a nejdelší pauza přes den. Jen čísla, bez známek a bez řady dní za sebou. Co není zapsané, není hladovění: noc se počítá jen mezi zapsanou večeří a zapsanou snídaní (dopolední svačina snídaní není), pauza jen ve dnech se třemi hlavními jídly a nejvýš osm hodin, delší bývá denní spánek po noční. Zapsané se počítá všechno, co má nějakou energii.
- L12 Nejvýš jeden nápad, kde vlákninu přidat, vždy z vlastních jídel, která se vejdou do limitu tuku. Nikdy jídlo, po kterém bylo kdykoli dřív zle, nadýmavé, nebo s neznámými příznaky. Nikdy zároveň s upozorněním na málo jídla. U nápadu stojí, že se má vláknina přidávat postupně a pít k ní.
- L13 Vláknina a pravidelnost jsou i ve zprávě pro lékaře. Na dnešku nic nepřibývá a nic neupozorňuje.
- L14 U silných potíží („hodně“) stojí hned stejný klidný rámeček: „Nečekej a volej 155 nebo 112“ (na čísla jde klepnout, 155 je velké), pod tím důvody po řádcích, a zvlášť kdy hned k lékaři nebo na pohotovost. U obojího stojí, že stačí aspoň jedno z toho. Slova se v něm nedělí. Kdo klepne na „hodně“, vidí ho hned, ať potíže začaly kdykoli, a na dnešku stojí jednou nahoře ještě 24 hodin od zápisu (nebo od změny), i když začaly předchozí dny a i když zápis teprve čeká v telefonu. Kdo ho na dnešku měl aspoň dvě vteřiny před sebou, má tam potom místo něj řádek „Nečekej a volej 155 nebo 112. Kdy?“, aby bylo vidět nové jídlo; klepnutím se rámeček vrátí celý a po každém dalším „hodně“ je zase celý, i když přišlo z jiného telefonu. Úplně nezmizí celých 24 hodin. Pak už je to jen záznam, stejně jako potíže zapsané zpětně o víc než týden. Když není známé, kdy zápis vznikl, rozhodují 3 dny od potíží. Funguje i bez signálu, zápis nezdrží, není to okno a aplikace sama nic nevyhodnocuje.
- L15 „Z čeho byla energie“: podíl tuku, sacharidů a bílkovin na energii v procentech, dohromady s ostatním vždy 100, jen z celých dnů a aspoň ze tří. Do součtu se tuk počítá podle pravděpodobného odhadu, protože i energie je ta pravděpodobná. Když je horní odhad vyšší, stojí tam rozmezí („tuk 11 až 36 %“), limit se totiž hlídá podle horního. Na gram tuku je 9 kcal, na gram sacharidů a bílkovin 4 kcal jako na obalu. Ostatní je vláknina, alkohol a nepřesnost odhadu a je to u něj napsané. Vedle stojí rozmezí EFSA pro zdravé dospělé jen jako informace, bez známky, barvy a rady. S dietou je u něj, že platí limit od lékaře. Že méně než 20 % z tuku není chyba, se řekne, jen když je pod 20 % i horní odhad.
- L16 „Pestrost“: sbalená karta v přehledu pod pravidelností, na dnešku ani ve zprávě pro lékaře není. Kolik z 9 skupin potravin (zelenina, ovoce, luštěniny, ořechy a semínka, mléčné, vejce, ryby, maso, přílohy a pečivo) bylo v celých zapsaných dnech, v kolika dnech a kolik různých rostlin. Skupina se pozná z názvu položky podle tabulky slov, model se nevolá.
  - Den skupinu má od 15 g. Smíšená položka se počítá do všech svých skupin. Máslo, smetana, olej, pití, chipsy a sladké nejsou žádná skupina, ani když jsou z ovoce nebo mléka, přidaný tuk se nepočítá. „Bez tuňáka“ není ryba, květákový řízek není maso, rostlinné náhražky nejsou to, co nahrazují.
  - Pod 5 celých dnů se neřekne nic. Když skupina nejde poznat u víc než čtvrtiny energie, ukážou se jen počty a napíše se to.
  - Nejvýš jedna věta: že je strava pestrá, nebo která skupina v zápisech není ani jednou (zelenina a ovoce od 10 celých dnů, ryby a luštěniny od 14), nebo co se opakuje k obědu a večeři (od 10 celých dnů). Věta mluví o zápisech, nikdy netvrdí, že to člověk nejedl, a říká, co opravit, když jedl.
  - Že skupina chybí, se řekne, jen když v zápisech období není ani stopa, ani v koláči nebo po slově „nebo“.
  - Kontrola potíží čte názvy opatrněji než počítání: platí i ryba v omáčce a ovoce v dortu. Když u jídla před potížemi název neříká, co v něm bylo, karta neřekne o žádné skupině, že chybí.
  - O skupině, po které bylo kdykoli zle, se nemluví, o luštěninách ani s dietou (nadýmají). O ořeších, mase, vejcích a mléčném nikdy. Po upozornění na málo jídla žádná věta.
  - Nápad jen ke skupině, která chybí, vlastní jídlo podle stejných pravidel jako L12, bez potraviny, která byla v jídle před potížemi, a jen když není nápad na vlákninu. Nikdy dva.
  - Bez známky, barvy, cíle a srovnání s minulým obdobím. Nechválí se počet různých věcí ani se neradí jíst jich víc.
  - U skupiny je, co taková potravina obecně přináší. Kolik vitamínů a minerálů člověk snědl, aplikace neodhaduje: byl by to odhad z odhadu a věta „máš málo“ by u některých byla pravda sotva v polovině případů.
  - **Hranice 7 skupin z 9, průměrně 5 za den, zelenina nebo ovoce v 5 dnech ze 7 a opakování ve víc než polovině dnů jsou naše volba, ne doporučení úřadu.** Také 9 skupin je vlastní rozdělení.

Zdroje k L10 až L16 (čteno 24. 12. 2026, L15 a L16 31. 12. 2026), aplikace z nich neodvozuje, co člověku je:

- Vláknina: 25 g denně dospělým stačí (EFSA, <https://www.efsa.europa.eu/en/press/news/nda100326>), asi 30 g, přidávat postupně a hodně pít (britští dietologové, <https://www.bda.uk.com/resource/fibre.html>), víc vlákniny při žlučových kamenech (NIDDK, <https://www.niddk.nih.gov/health-information/digestive-diseases/gallstones/eating-diet-nutrition>).
- Podíly energie: sacharidy 45 až 60 %, tuky 20 až 35 % pro dospělé (EFSA, <https://www.efsa.europa.eu/en/press/news/nda100326>, sacharidy <https://doi.org/10.2903/j.efsa.2010.1462>). Energie v gramu: příloha XIV nařízení (EU) č. 1169/2011.
- Pestrost: skupiny za den a práh 15 g jsou podle ukazatele MDD-W (FAO, <https://www.fao.org/nutrition/assessment/tools/minimum-dietary-diversity-women/en>, <https://www.fao.org/gift-individual-food-consumption/methodology/indicators-and-summary-statistics/dietary-diversity/en>): aspoň 5 z 10 skupin za den. Je ověřený pro skupiny žen 15 až 49 let, ne pro hodnocení jednoho člověka, proto tu není známka. Zelenina a ovoce: aspoň 400 g denně bez brambor (WHO, <https://www.who.int/news-room/fact-sheets/detail/healthy-diet>); počítají se jen dny, gramy se u smíšených jídel nevědí. Různé rostliny jsou jen počet: studie s 30 rostlinami týdně ukázala jen souvislost (American Gut, <https://pmc.ncbi.nlm.nih.gov/articles/PMC5954204/>, čteno z tiskové zprávy <https://today.ucsd.edu/story/whats-in-your-gut>). Že větší rozmanitost sama nevede k lepší váze ani stravě: AHA 2018, <https://www.eurekalert.org/news-releases/518667>. Co skupiny přinášejí, je spočítané z hodnot USDA FoodData Central proti referenčním hodnotám z přílohy XIII nařízení (EU) č. 1169/2011, vláknina, ořechy a přílohy jsou obecná znalost.
- Pravidelná jídla: nemocnice Cambridge, <https://www.cuh.nhs.uk/patient-information/dietary-advice-for-patients-with-gallstones/>.
- Kdy nečekat: NHS, <https://www.nhs.uk/conditions/gallstones/symptoms/> (náhlá prudká bolest, bolest do zad se zvracením, horečka nebo zimnice, žlutá kůže nebo oči: záchranka či pohotovost; bolest přes 30 minut: rychle lékař), <https://www.nhs.uk/conditions/diarrhoea-and-vomiting/> (kdo zvrací a neudrží tekutiny: rychle lékař), <https://www.nhs.uk/conditions/jaundice/>, NIDDK, <https://www.niddk.nih.gov/health-information/digestive-diseases/gallstones/symptoms-causes> (hned k lékaři i s bolestí na několik hodin, zvracením, mírnou horečkou, tmavou močí a světlou stolicí). Kde se liší, platí přísnější. České zdroje se shodují: při velké bolesti ihned (VZP, <https://www.vzp.cz/o-nas/tiskove-centrum/otazky-tydne/lecba-zlucnikove-koliky>). Čísla: 155 záchranná služba, 112 tísňová linka (<https://portal.gov.cz/sluzby-vs/tisnove-volani-S2824>).

## Méně práce (M)

- M1 „Moje jídlo“: jídlo z deníku si jde uložit a příště zapsat jedním klepnutím, i po částech („zbylo na zítra“). Kopie i na víc dní najednou.
- M2 Pamatuje si opravy: opravené hodnoty stejného jídla nabídne příště server. Model nic navíc nedostává, každý rozbor zůstává samostatný. Hodnoty suché potraviny (těstoviny podle obalu) se nenabízejí k uvařené a naopak, i když se jmenují stejně: byly by vedle o vodu z vaření. Pozná se to podle energie bez tuku: jedna má na 100 g aspoň 230 kcal a druhá aspoň 1,5krát méně. Tučnější nebo libovější druh se proto nabídne dál, obyčejný džem k light džemu ne; chybějící nabídka nevadí, dvojnásobek ano.
- M3 Oprava jednou větou („bylo to na másle, snědl jsem půl“) u zapsaného jídla, nepovinná. Je na malé změny a zbytek nechá být. Když věta říká, co něco doopravdy je, správné jídlo nahradí to špatné, nezůstanou obě. Když věta vyjmenuje, co bylo v omáčce, pomazánce nebo salátu, nahradí to tu položku a nepřičte se k ní, jen „ještě“ a „navíc“ přidává. Váha ve větě je u těstovin, rýže a luštěnin za sucha jako v Z1.
- M4 Podezřelá jídla k potížím (L9): co se opakuje, s počtem případů a bez tvrzení o diagnóze.
- M5 Tisknutelná zpráva pro lékaře: tuk, váha a potíže za zvolené období.
- M6 Připomínka: nejvýš jedna denně, vypnutá, dokud ji člověk nezapne, jen u ikony na ploše.
- M7 Čárový kód ve stejném foťáku, hodnoty z Open Food Facts nebo z vlastních potravin.
- M8 Tabulka jako na obalu u každého jídla a pod dnem: energie v kJ i kcal, tuky, z toho nasycené a nenasycené, sacharidy, z toho cukry, vláknina, bílkoviny, sůl. U jídla za všechno, co se snědlo, a ve 100 g, u dne sbalená pod jídly. Nasycené tuky, cukry a sůl jsou z obalu, ze základních potravin, z odhadu modelu nebo od člověka a nic se podle nich nepočítá: ani vhodnost, ani limity, cíle a rady, a nemají barvu ani známku. Neznámé není nula (O6): je „neví se“, součet s neznámou částí je „aspoň“. Nenasycené tuky jsou vždy dopočítané, tuky bez nasycených, proto „asi“. Vyplnit je nikdo nemusí a zápis kvůli nim nemá ani klepnutí navíc (O1).
- M9 Obvyklé jídlo na dnešku: co bylo v tuhle denní dobu aspoň 4krát za 30 dní, stojí pod dnešními jídly jako jeden řádek a zapíše se jedním klepnutím, s pruhem „Vrátit“. Jen dokud k tomu jídlu dnes nic není, nikdy spolu s „Co si dát“, nikdy samo a ne to, po čem bývají potíže. Jídlo s něčím neznámým nebo s tukem nad to, co zbývá, ukáže tuk a stupeň a nejdřív se otevře, podle stejného pravidla jako recepty v „Znovu“ (R5). Funguje i bez signálu, stupeň pak přijde se signálem.
- M10 Víc fotek najednou: z galerie jde vybrat 2 až 10 fotek a zapsat je jedním tlačítkem. Každá má den, čas a druh jídla podle svých údajů, které jdou změnit. Fotky do 20 minut od první jsou předem jedno jídlo se společným časem (polévka a hlavní jídlo, talíř a etiketa, dva pohledy); jedním klepnutím se přepne na Každá zvlášť a zpátky a fotku do tří hodin od předchozího jídla k němu jde přidat. Jedno jídlo má nejvýš 4 fotky, jeden záznam a jeden rozbor, který dostane všechny najednou a stejný talíř počítá jen jednou; do denního limitu je to jeden rozbor. Když jich je blízko sebe víc, počítá se každá zvlášť a řekne se to. Záznam ukazuje všechny své fotky a smažou se s ním. Fotky bez času (snímky obrazovky) jsou předem každá zvlášť, dokud se neřekne Jedno jídlo, a na den se u nich zeptá jednou pro všechny. Kolik rozborů dnes zbývá a které fotky zůstanou bez hodnot, se řekne před odesláním. Fotky se zmenšují po jedné tak, aby jich do jednoho jídla šlo dohromady nejvýš 1,2 MB, a frontou (Z4) odchází jídlo po jídle, vždy se všemi svými fotkami, nebo vůbec; jídlo, které na slabém signálu neprojde, pustí ostatní před sebe: zavřená aplikace, druhé okno, výpadek ani dvojí klepnutí nic neztratí ani nezdvojí, a co se nestihlo připravit, se řekne.
- M11 Výrobek podle názvu, když není po ruce obal ani kód: jedno hledání pod „Jinak“, v „Znovu“ a při ručním skládání jídla. Vlastní jídla a základní potraviny (Z13) najde hned a i bez signálu, výrobky v Open Food Facts až po klepnutí na „Hledat výrobky“ nebo na klávesu Hledat, nikdy při psaní. Tam jdou jen napsaná slova, od serveru, a u tlačítka je to napsané; vypne se to společně s čárovými kódy. U výsledku je název se značkou, tuk, energie a balení; neznámý tuk se řekne, nikdy není nula. Vybraný výrobek pokračuje stejně jako načtený kód (M7), hodnoty v seznamu se nezapisují. Když se hodnoty nezjistí hned, výrobek se jmenuje tak, jak byl v seznamu. I v ručně skládaném jídle je u něj napsané, co na jeho hodnotách nesedí. Dotazů smí být málo a platí to pro celý server: když dojdou nebo Open Food Facts neodpovídá, řekne to věta a zbytek hledání funguje dál.
- M12 Hledat ve „Znovu“ jde ve všem, co člověk za poslední rok jedl, i když to nabídka bez psaní už neukazuje (nejvýš 2000 různých jídel a 2000 potravin, od nejčastějších). Každé jídlo je tam jednou, s hodnotami, se kterými se jedlo naposledy. Bez signálu se hledá v tom, co telefon zná, a obrazovka řekne, ze kterého dne to je. Potravina otevřená z hledání má hodnoty přímo z deníku; když se je nepodaří načíst, aplikace to řekne, před uložením je ověří, a když se od deníku liší, zeptá se, které platí. Na čísla, která člověk napsal sám, se neptá, na chybějící varování (třeba smažené) ano. Když deník na ověření neodpoví, jde zkusit znovu, nebo nechat svoje.

## Recepty (R)

Hrnec se uvaří jednou a jí se několikrát. Každý talíř z něj nemá být nový odhad.

- R1 Recept je „moje jídlo“ (M1) na víc porcí, ne nová věc vedle něj: stejný seznam, stejné zapsání jedním klepnutím, stejné návrhy. Má navíc počet porcí a nepovinnou hmotnost hotového jídla. Suroviny jsou položky jako v záznamu: ručně, z vlastní potraviny, podle čárového kódu nebo odhadnuté.
- R2 Hodnoty na porci a na 100 g hotového jídla, včetně horního odhadu tuku. Vyvařená nebo nasáklá voda mění hmotnost, nikdy hodnoty. Bez zvážení hotového jídla se jí jen po porcích, aplikace gramy neodhaduje ani nesčítá ze surovin.
- R3 Neznámé zůstává neznámé: surovina, u které hodnoty nejde zjistit, zůstane u receptu i u snědeného záznamu pod svým jménem, aby šla doplnit později. Recept ani záznam s ní nikdy nevypadají jako úplné: součty, vhodnost (nejlépe „opatrně“) i lehčí verze říkají, že část chybí, a aplikace netvrdí, že se vejdou. Sůl, koření, bylinky a voda neznámé nejsou, mají nuly.
- R4 Založení s nejmenší námahou: z věty nebo vloženého textu („300 g kuřecích prsou, 2 lžíce oleje, 200 g rýže, pro 4“), z fotky receptu, nebo ze záznamu v deníku. Rozbor jde stejnou cestou jako jídlo (Z4, Z8, N4). Vznikne návrh, uloží se, až ho člověk potvrdí nebo opraví.
- R5 Jídlo z receptu: porce, jejich část i násobek, nebo gramy. Před zapsáním je vidět vhodnost a dopad na den jako u dotazu (Q2, O2). Ze seznamu „Znovu“ se jedním klepnutím zapíše tolik co minule; s neznámou surovinou nebo s tukem nad limit na jídlo se nejdřív ukáže vhodnost. Zápis je obyčejný záznam s vlastní kopií hodnot (Z12), opakovaný požadavek ho nezapíše dvakrát. Načatý hrnec, ze kterého podle zápisů něco zbývá, je mezi rychlými jídly pod „Jinak“, obvyklé jídlo nevytlačí. Kolik toho bylo podle váhy, ukazuje aplikace v gramech, ne jako zlomek porce.
- R6 Lehčí verze: která surovina přináší nejvíc tuku a kolik by měla porce bez ní nebo s polovinou. Počítá aplikace, ne model.
- R7 Vlastní jídla a recepty jsou v exportu JSON.

## Zkratky v iPhonu (K)

Web na iPhonu neumí přijmout fotku ze Sdílet ani přečíst Zdraví, Zkratky ano.

- K1 V nastavení si každý vytvoří osobní klíč pro Zkratky v iPhonu. Ukáže se jednou, uložený je jen otisk. Klíčů je nejvýš 5, u každého je název a kdy byl naposledy použitý, zrušit jde kdykoli, aplikace se jen zeptá.
- K2 Klíč umí jen zapsat jídlo, položit dotaz, zapsat váhu a přečíst jednu větu o dnešku. Nic jiného s ním nejde přečíst, změnit ani smazat. Ani odmítnutí neřekne nic, co už v deníku je: uloženou váhu ani jídla jiných dnů.
- K3 Klíče zruší změna i reset hesla, zablokování účtu a odpojení, odebrání nebo výměna jeho Googlu (G4). Odhlášení ostatních zařízení jen tehdy, když si to člověk zapne (U4). Přechod na přihlášení jen přes Google je nechá.
- K4 Fotka nebo text ze Zkratky projde stejnou cestou, limity a rozborem jako z aplikace (Z4, Z8, N4) a v deníku se nijak neliší.
- K5 Odpověď je jedna česká věta do oznámení. Když je rozbor hotový do 20 sekund, je v ní výsledek, stupeň a zbytek dne. Stupeň říká stejnými slovy jako aplikace, z jednoho posouzení na serveru: lehké jídlo po tučném je „samo v pohodě“. U jídla z jiného dne jen výsledek. Jinak řekne, že je zapsáno a hodnoty se počítají. Gramy tuku a energie jsou v ní celé, zaokrouhlené stejně jako na stránkách, desetiny má jen váha. Stejně přijde i odmítnutí, telefon ho nepozná jako chybu spojení.
- K6 Stejná fotka poslaná dvakrát je jedno jídlo.
- K7 Váha ze Zdraví nikdy nepřepíše váhu, která už ten den je, a neobvyklou ani starší než týden neuloží. Po třech neobvyklých za den klíč do dalšího dne žádnou váhu nezapíše.
- K8 Návod v aplikaci vede krok za krokem. Bez Zkratek funguje všechno dál.
- K9 Připomínka přes Zkratky: v určenou dobu se telefon zeptá deníku a oznámení ukáže, když chybí oběd (od 15:00) nebo večeře (od 20:00). V den bez jediného zápisu mlčí. Když klíč přestane platit, řekne to. Aplikace sama žádné oznámení neposílá.

## Přístup ke čtení (C)

Aby šel vlastní deník i s fotkami dát programu na vlastním počítači, třeba na hledání, kde se rozbor plete, a nemusel dostat heslo.

- C1 V Nastavení si každý vytvoří klíč „Přístup ke čtení“. Chce to stejný důkaz jako jiné citlivé změny: heslo, jen s Googlem nové kolečko přes Google, a kód, když je zapnutý druhý krok. Klíč se ukáže jednou, uložený je jen otisk. Je u něj název, kdy vznikl, kdy byl naposledy použitý a kdy skončí, zrušit jde kdykoli a hned. Nejvýš 3.
- C2 Klíč má vždycky konec: běžně 30 dní, nejvýš 90. Zruší ho i všechno, co ruší klíče pro Zkratky (K3).
- C3 Klíč jen čte, a jen údaje svého účtu, i když je to správce: žádné účty, útrata, nastavení, klíče ani přihlášení. Klíč pro Zkratky nečte a tenhle nezapisuje. Přihlášení v prohlížeči tu neplatí.
- C4 Přečte zapsaná jídla s hodnotami, poznámkou, fotkami a vším, co je o rozboru uložené: přesnější model ano nebo ne, jistota, otázka a odpověď, chyba, poslední oprava větou a co bylo před ní. K tomu první a poslední odpověď modelu tak, jak přišla (který model, název, položky, jistota), i když ji pak někdo změnil rukou, větou nebo návrhem. U jídel z doby před touhle verzí zůstane neznámá. Smaže se s jídlem, na stránkách ani v exportech není. Zásah rukou řekne jen tam, kde je jistý.
- C5 Nepřečte váhu, pas, potíže, profil ani nic dalšího o zdraví. Obrazovka říká, co klíč přečte, co ne a že to přečte každý, kdo ho má.
- C6 Limit je na počet dotazů za minutu a na špatné klíče, ty jsou v logu jako neúspěšné přihlášení. Klíč není v žádné adrese ani logu.
- C7 `tools/download-diary.py` stáhne jídla a fotky do složky, kterou člověk zadá. Naváže i s novým klíčem, ale do jedné složky jen jeden účet. Složka je jen pro něj a nepatří do žádného repozitáře.

## Udržet váhu a pas (V)

Kolísání váhy zatěžuje žlučník víc než váha sama, proto dosažením cíle práce nekončí.

- V1 Jakmile trend váhy dojde na cílovou váhu, aplikace nabídne „Držet a hlídat“, jedním klepnutím. Cíl energie pak vychází ze záměru „držet váhu“ a z držené váhy, ne z té dnešní: kdo přibral, nedostane víc jídla, kdo zhubl, nedostane míň. Rozdíl proti dnešní potřebě je nejvýš jako u nejpomalejšího tempa (L1) a bezpečné minimum platí dál. Počítá se na jediném místě. Nabídka po odmítnutí u téže cílové váhy už nepřijde. Dětem se nenabízí.
- V2 Když se trend od držené váhy vzdálí o víc než 1,5 kg, aplikace to řekne jednou, klidně a s jednou věcí, kterou jde udělat. Pak mlčí, dokud se trend nevrátí (na 1 kg a blíž) a znovu nevzdálí. Rozhoduje trend aspoň ze tří vážení za týden a víc, ne jedno číslo. Vracet se má pomalu, rychlé hubnutí je pro žlučník rizikem (L1).
- V3 Obvod pasu je nepovinné číslo vedle váhy: den a centimetry na desetiny, jeden za den, s grafem pod váhou. Oprava, smazání, druhý telefon i zápis bez signálu fungují jako u váhy. Číslo o víc než 10 cm jiné než naposledy uloží až po otázce. K měření aplikace nevyzývá.
- V4 Pas se neznámkuje, nic u něj není červené. Poměr k výšce a doporučení držet pas pod polovinou výšky se ukáže jen dospělým se známou výškou a váhou, ne při podváze a ne při BMI 35 a víc. Věta je stejná, ať číslo vyjde jakkoli.
- V5 Pas je v exportu CSV i JSON a ve zprávě pro lékaře, tam jen když nějaký je.
- V6 Záměr „zhubnout“ se nenabídne tomu, kdo je na spodní hranici zdravé váhy nebo pod ní.

Nechceme: odznaky a série, skóre člověka, půst, fotky a odhady postavy, chat s modelem nad historií, reklamy.

## Přihlášení přes Google (G)

Aby aplikace dostupná z internetu nemusela mít vlastní hesla. Zapíná ho ten, kdo aplikaci provozuje, proměnnými prostředí; bez nich je vše jako dřív.

- G1 S `FOOD_GOOGLE_CLIENT_ID` a `FOOD_GOOGLE_CLIENT_SECRET` je na přihlášení i tlačítko „Přihlásit se přes Google“. S `FOOD_LOGIN=google` je to jediná cesta: přihlášení heslem, jeho změnu i reset, založení účtu s heslem server odmítne, i když si o to někdo řekne bez stránky. Na stránkách pro ně není místo. Přihlášení, která vznikla heslem nebo Googlem, který už k účtu připojený není, při prvním startu skončí, protože heslo mohl znát i někdo jiný; přihlášení přes Google zůstanou.
- G2 Dovnitř smí jen účet, který v aplikaci už je a Google má přiřazený. Sám nevznikne nikdy. Cizí účet dostane jednu klidnou větu, pořád stejnou, takže se nedozví, kdo tu účet má.
- G3 Google k účtu přiřadí jeho vlastník v Nastavení, nebo správce napsáním e-mailu. E-mail je jen pozvánka na první přihlášení, platí 14 dní: platí jen ověřený (`email_verified`), bez ohledu na velikost písmen. Tím přihlášením se účet sváže s neměnným `sub` a e-mail je dál jen popisek. Změněný nebo znovu použitý e-mail proto cizí účet neotevře.
- G4 Připojení, odpojení, napsání e-mailu k účtu a totéž, co chce potvrzení správce jinde, chce nový důkaz totožnosti, ne jen přihlášené zařízení. S hesly je to heslo a případně kód. V režimu jen s Googlem je to nové kolečko přes Google, stejný `sub`, platné pár minut jen pro tuhle relaci. Každé přiřazení i odebrání je v logu. Připojený účet s datem je vidět v Nastavení i při změně hesla, kde jde rovnou odpojit (s druhým krokem jen s kódem), protože ho mohl přidat ten, kdo znal staré heslo. Heslo nastavené správcem nebo příkazem Google odpojí. Odpojení, odebrání i příkaz `food google JMÉNO E-MAIL` zruší i klíče účtu pro Zkratky a ke čtení. Nový klíč pro Zkratky důkaz nechce, ani s hesly, ani jen s Googlem, umí totiž jen málo (K2). Klíč ke čtení ho chce vždy (C1).
- G5 Nezamknout se: aplikace při startu do logu a na stránku řekne, když se v režimu jen s Googlem ještě žádný správce přes Google nepřihlásil (pouhá pozvánka se nepočítá), a posledního takového nedovolí odpojit, zablokovat ani zbavit role. Příkaz `food google` v kontejneru vypíše, kdo se může přihlásit, `food google JMÉNO E-MAIL` přiřadí e-mail účtu. Ten i `food reset-password JMÉNO` účet zároveň odblokuje a s `--admin` na konci mu dá roli správce, protože ji mohl vzít cizí správce; co udělal, vypíše.
- G6 První správce v režimu jen s Googlem: jednorázový kód z logu (U2) a jméno, pak Google. Žádné heslo nevznikne.
- G7 Po přihlášení přes Google se aplikace na vlastní druhý krok (U6) neptá, přihlášení hlídá Google. Obrazovky to říkají.
- G8 Google neodpovídá: do deseti vteřin srozumitelná věta a jde to zkusit znovu. Kdo je přihlášený, nic nepozná, aplikace Google jindy nepotřebuje.
- G9 Zápisy, které čekají na signál, přihlášení přežijí a odešlou se jen jako jejich autor.
- G10 Druhý krok (U6) jde i v režimu jen s Googlem kdykoli zapnout: čerstvý důkaz přes Google (G4), pak první správný kód a záložní kódy. Vypnutí a nové záložní kódy chtějí ten důkaz i kód, nebo záložní kód. Kód se zadává s důkazem ke správě účtů, ne při přihlášení. Správci bez něj to stránka Účty nabídne jednou větou. Meze hádání a jedno použití kódu platí jako s hesly. Kdo o všechno přijde, tomu ho vypne jiný správce novým e-mailem u účtu nebo příkaz `food google JMÉNO E-MAIL`.
- G11 Když je Google na serveru vypnutý, připojený účet je v Nastavení dál vidět a jde odpojit, protože po zapnutí zase otevírá.

Návrh:

1. OpenID Connect, authorization code s PKCE (S256), rozsah jen `openid email`. Adresy Googlu jsou v programu, ne z internetu.
2. Pokus o přihlášení nemá na serveru žádnou paměť, protože ho může začít kdokoli. Prohlížeč dostane cookie (`__Host-`, `HttpOnly`, `Lax`, 15 minut) s náhodným tajemstvím, účelem a pečetí HMAC klíčem, který vznikl při startu aplikace. `state`, `nonce` a ověřovací řetězec PKCE se z tajemství odvozují jednosměrně. Použité pokusy si server chvíli pamatuje, v omezeném počtu, takže druhý návrat se stejným `state` neprojde. Dvě okna téhož prohlížeče sdílejí jeden pokus.
3. Google vrací prohlížeč na `https://JMÉNO/google`, kde jméno je z `FOOD_PUBLIC_HOST`. Je to stránka aplikace: kód hned odstraní z adresy a pošle ho serveru vlastním požadavkem `POST`. Díky tomu dorazí i cookie přihlášení se `SameSite=Strict`, platí kontrola `Origin`, návrat sám nic nemění a cizí odkaz s cizím kódem narazí na chybějící cookie. Service worker tu adresu nezná.
4. ID token server převezme přímo z adresy Googlu přes TLS, po předložení `client_secret`. Google pro ten případ kontrolu podpisu nevyžaduje, protože token neprošel nikým dalším, a každá kontrola navíc by znamenala stahovat další klíče a další knihovnu. Kontroluje se `iss`, `aud` (i `azp`), `exp`, `nonce` a pro pozvánku `email_verified`. Tokeny se neukládají a nic jiného se s nimi nedělá.
5. Důkaz totožnosti přes Google má mez: [Google vynucení nového přihlášení nepodporuje](https://developers.google.com/identity/siwg/security-bundle) a čas posledního přihlášení (`auth_time`) posílá jen ověřeným a zveřejněným aplikacím, které si ho zapnou. Aplikace proto o nové přihlášení žádá (`max_age=0`, v dokumentaci Googlu není, zbývá vyzkoušet), `auth_time` si vyžádá a starší než pár minut odmítne; když nepřijde, dokazuje kolečko jen to, že je v zařízení přihlášený správný účet Googlu. Kdo má zapnutý druhý krok, zadá navíc kód.

## Nápověda (H)

- H1 Stránka Nápověda se otevírá z Nastavení a z hlavičky nabídky Jinak, nikdy sama. Je celá v aplikaci, takže funguje bez signálu.
- H2 Tři části: jak začít ve čtyřech krocích, co dělá které tlačítko podle toho, co člověk chce, a jak to funguje uvnitř. Vysvětlení se rozbalují, hledá se ve všech třech a bez ohledu na diakritiku.
- H3 U každého zdroje (AI, internet, databáze serveru, telefon, obyčejné počítání) je, co se odtud bere, co přesně se posílá, jestli to stojí peníze, jestli to ubírá z denního počtu a co bez signálu.
- H4 Nemluví o tom, co je vypnuté nebo patří jinému: AI, Open Food Facts, Google, dieta, správa účtů.
- H5 Názvy tlačítek jsou přesně ty z obrazovek, hlídá to test. Každá věta o tom, co kam odchází, se mění zároveň s kódem, který to posílá.
- H6 Očekávaná útrata za měsíc podle počtu fotek denně se počítá z ceny rozboru, kterou ví server (`src/models.rs`), pro modely, které má účet nastavené. Stejná čísla ukazují Účty.
- H7 Krátké video jen tehdy, když ho sestavení obsahuje. Nic se z něj nenačte, dokud ho člověk nepustí, a telefon si ho neukládá. Pod ním je, odkud jsou fotky jídel, a na rozbalení slova z titulků, ze stejného souboru `napoveda.vtt`.

## Provoz (N)

- N1 Co nejmenší spotřeba RAM, změřená; podle ní limit kontejneru.
- N2 Rust, SQLite, web bez frameworku v jedné binárce. Česky, hlavně pro mobil.
- N3 Klíč k API jen v proměnné prostředí, nikdy v prohlížeči, logu ani databázi. Bez klíče funguje vše kromě rozboru.
- N4 Denní limit rozborů na uživatele, výchozí z proměnné, u jednotlivých účtů podle U8. Výchozí model Haiku 5.5, přesnější Sonnet 5.6, oba jdou změnit proměnnou a u jednotlivých účtů podle U9. Když provozovateli dojde měsíční limit útraty u API, aplikace to řekne jako vlastní důvod, ne jako chybu nastavení ani přetížení; jídlo zůstane zapsané a samo se nic znovu neposílá.
- N5 Obraz bez roota, souborový systém jen pro čtení, data ve volume `/data`.
- N6 Velká fotka jídla v deníku se po 90 dnech smaže, náhled zůstává. Strop na velikost není, místo je vidět v Účtech (U7). Fotky dotazů a návrhů receptů zmizí s nimi po 30 dnech.
- N7 Obrazovky se navrhují a zkoušejí pro iPhone 16 Pro a iPhone 18 Pro (402 × 874 bodů, Safari i ikona na ploše): výřez nahoře a lišta dole nic nezakrývají, ovládá se palcem, klávesnice nezakryje pole ani tlačítko, psaní do pole stránku nepřiblíží. Žádná funkce přitom nesmí selhat na jiném telefonu ani na počítači.
- N8 Je to webová stránka. Na iPhonu jde ze Safari přidat na plochu a pak se chová jako aplikace: vlastní ikona a název, celá obrazovka bez lišty prohlížeče, přihlášení vydrží, focení otevře fotoaparát. Nic z toho nesmí být podmínkou, v běžném Safari funguje vše také.
- N9 Provoz z internetu: ani přihlášený člověk nesmí vyčerpat paměť kontejneru. Nejvýš 60 nových jídel na den, omezená délka názvů v jednom záznamu a nejvýš dvě velké odpovědi najednou, jedna na člověka. Hledání toho, co se opakuje před potížemi, a zpráva pro lékaře se odmítnou, když je v období tolik různých jídel, že by se do paměti nevešla. Neúspěšné přihlášení je v logu, bez jména a hesla.

## Další verze

- 0.2: štíhlá linie L6 až L9, méně práce M1 až M5, hledání v Open Food Facts (data držet odděleně kvůli ODbL), čárové kódy.
- 0.3: připomínka (M6), podrobnější statistiky. Pitný režim a aktivity jen když se ukáže, že chybí; s hlídáním tuku nesouvisí.
- 0.6: recepty (R).
- 0.7: tuk navíc (D7 až D9), základní potraviny (Z13), obvyklé jídlo (M9), víc fotek najednou (M10), Zkratky v iPhonu (K), udržet váhu a pas (V), vláknina a pravidelnost (L10 až L13), kdy nečekat a volat (L14), druhý krok přihlášení (U6), přihlášení přes Google (G), provoz z internetu (N9).
- 0.9.0: výživové hodnoty jako na obalu (M8), výrobky podle názvu (M11), nápověda v aplikaci s filmem (H), spotřeba AI, limit a volba modelů pro každý účet (U7 až U9), velké fotky 90 dní (N6).
- 0.9.1: hledání v celém posledním roce (M12), hledání ve vlastních potravinách, připomínka přes Zkratky (K9).
- 0.10.0: čtvrt roku po týdnech a průměry jen z celých dnů.
- 0.11.0: varování na tuk před uložením ručně složeného jídla (D10), kusy u základních potravin (Z14).
- 0.11.1: poznámka se neztratí při odesílání jídla, opravená nebo smazaná vlastní potravina platí hned, řádky se při výpadku signálu neposunou, rada jíst víc mluví po tučných dnech o netučném jídle.
- 0.12.0: klíč, se kterým si program na vlastním počítači přečte jídla a fotky svého účtu, a nástroj na jejich stažení (C), první a poslední odpověď modelu zůstává uložená tak, jak přišla.
- 0.13.0: poznámka k rozpoznanému jídlu ho rozpozná znovu a nahradí, co bylo špatně, místo aby se k tomu jen přidala, na dnešku i na obrazovce jídla a s cestou zpátky; co sis upravil sám, se jen opraví, dokud nechceš nové rozpoznání.
- 0.13.1: napsaná váha těstovin, rýže a luštěnin je za sucha, hodnoty suché potraviny se nenabízejí k uvařené, vyjmenované suroviny nahradí omáčku nebo pomazánku, místo aby se přičetly, a popis potíží má u jídla vlastní tlačítko.
- 0.13.2: malé věci (chlebíček, jednohubka, plátek, sušenka) se neodhadují jako celé jídlo, u společného stolu se počítá jen talíř před tebou, ruka na fotce je měřítko i bez zadané délky.
- 0.16.0: průměry všech hodnot na den za týden, měsíc a čtvrt roku, graf kterékoli z nich (P4) a z čeho byla energie (L15).
- 0.17.0: pestrost podle skupin potravin (L16).
