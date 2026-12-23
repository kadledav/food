# food: zadání první verze

Self-hosted jídelníček pro několik lidí. Jídlo se zapisuje hlavně tak, že ho
člověk vyfotí; hodnoty odhadne Claude a člověk je potvrdí nebo opraví.
Repozitář je veřejný: žádná osobní data, adresy ani hesla, ukázky jen vymyšlené.

## Účty (U)

- U1 Přihlášení jménem a heslem, zařízení zůstává přihlášené. Bez veřejné registrace.
- U2 Prvního správce založí jednorázový kód, který aplikace při prázdné databázi vypíše do logu.
- U3 Správce zakládá účty, nastavuje nové heslo, blokuje a odblokuje. Poslední aktivní správce se nedá zablokovat ani zbavit role.
- U4 Každý si mění vlastní heslo. Změna, reset i zablokování odhlásí ostatní zařízení toho účtu.
- U5 Jídelníček, fotky, váha, profil a export vidí jen vlastník, ani správce ne.

## Zápis jídla (Z)

- Z1 Fotka z telefonu (foťák nebo galerie), zmenšená už v telefonu na 1280 px a zbavená metadat, k ní nepovinná poznámka o jedné až dvou větách.
- Z2 Totéž jen textem, bez fotky („dva rohlíky s máslem“).
- Z3 Výsledek: položky s názvem, gramy, energií, bílkovinami, sacharidy, tuky a vlákninou, u tuku i horní odhad. Uložený záznam je hned v jídelníčku, opravuje se jedním klepnutím.
- Z4 Rozbor běží na serveru na pozadí. Zamčený telefon, výpadek sítě ani restart serveru nesmí jídlo ztratit ani poslat dvakrát.
- Z5 Nejvýš jedna doplňující otázka, jen když odpověď výrazně změní výsledek. Dá se přeskočit a záznam platí i bez odpovědi.
- Z6 „Zkusit přesněji“ pošle stejný vstup silnějšímu modelu.
- Z7 Fotka obalu s tabulkou hodnot: hodnoty se přečtou a výrobek se nabídne k uložení mezi vlastní potraviny.
- Z8 Každý rozbor je samostatný dotaz s čistým kontextem. Neposílá se jméno, profil ani historie, jen fotka, poznámka, případná délka ruky a to, zda se hodnotí dieta.
- Z9 Ruka jako měřítko: v profilu nepovinná délka ruky v cm. Je-li zadaná a ruka na fotce, slouží k odhadu velikosti porce.
- Z10 Ručně: vlastní potraviny (hodnoty na 100 g), naposledy použité, kopie dřívějšího jídla.
- Z11 Záznam má den, čas a druh jídla. Ten se předvyplní podle hodiny, čas u fotky podle okamžiku odeslání.
- Z12 Záznam nese vlastní kopii hodnot, pozdější změna potraviny historii nemění.

## Dotaz před jídlem (Q)

- Q1 Režim „Můžu tohle?“: fotka jídla, jídelního lístku nebo obalu, případně jen text. Vrátí, co to obsahuje, odhad hodnot a vhodnost podle diety s krátkým důvodem. Do jídelníčku se nic nezapíše a do denních součtů se to nepočítá.
- Q2 U jídelního lístku vyhodnotí každé rozpoznané jídlo zvlášť a seřadí je od nejvhodnějšího. Vhodnost počítá stejný modul jako u zápisu, včetně tuku, který dnes ještě zbývá.
- Q3 U jídla může přidat jednu radu, jak ho upravit („bez omáčky“, „dušené místo smaženého“).
- Q4 „Dám si tohle“ zapíše vybrané jídlo do jídelníčku bez dalšího volání modelu.
- Q5 Bez zapnuté diety ukáže obsah a hodnoty, jen bez stupně vhodnosti.
- Q6 Dotaz se počítá do denního limitu rozborů, platí pro něj Z4 a Z8. Zůstává v soukromé historii 30 dní, pak se smaže i s fotkou.

## Přehled (P)

- P1 Den: energie, bílkoviny, sacharidy, tuky a vláknina proti cíli, jídla v pořadí času.
- P2 Cíl z výšky, váhy, roku narození, pohlaví, aktivity a záměru, ručně přepsatelný.
- P3 Zápis váhy a graf.
- P4 Týden a měsíc: průměry a průběh energie a tuku.
- P5 Export vlastních dat za období: CSV pro Excel (den, čas, jídlo, položky, hodnoty) a JSON.

## Šetřící (nízkotučná) dieta (D)

- D1 Volitelná pro každého zvlášť. Limit tuku na jídlo a na den, předvyplněný orientační hodnotou s výzvou upravit ho podle lékaře.
- D2 U každého jídla stupeň v pohodě / opatrně / radši ne a krátký důvod. Stupeň počítá aplikace z tuku a z příznaků, které vrátí rozbor (smažené, tučné maso, smetana, alkohol, ostré, nadýmavé).
- D3 „Radši ne“ už podle pravděpodobného tuku nad limitem, „opatrně“ podle horního odhadu nebo příznaku. Neznámé příznaky nesmí vyjít jako „v pohodě“.
- D4 Zbývající tuk na dnešek je vidět na hlavní obrazovce.
- D6 U jídla nad limit aplikace řekne, jaká část porce se vejde („do limitu asi půlka“), podle limitu na jídlo a zbytku dne.
- D5 Aplikace nikde netvrdí, že nahrazuje lékaře.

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

## Provoz (N)

- N1 Co nejmenší spotřeba RAM, změřená; podle ní limit kontejneru.
- N2 Rust, SQLite, web bez frameworku v jedné binárce. Česky, hlavně pro mobil.
- N3 Klíč k API jen v proměnné prostředí, nikdy v prohlížeči, logu ani databázi. Bez klíče funguje vše kromě rozboru.
- N4 Denní limit rozborů na uživatele. Výchozí model Haiku 5.5, přesnější Sonnet 5.6, oba jdou změnit proměnnou.
- N5 Obraz bez roota, souborový systém jen pro čtení, data ve volume `/data`.
- N6 Velká fotka se po 30 dnech smaže, náhled zůstává.
- N7 Obrazovky se navrhují a zkoušejí pro iPhone 16 Pro a iPhone 18 Pro (402 × 874 bodů, Safari i ikona na ploše): výřez nahoře a lišta dole nic nezakrývají, ovládá se palcem, klávesnice nezakryje pole ani tlačítko, psaní do pole stránku nepřiblíží. Žádná funkce přitom nesmí selhat na jiném telefonu ani na počítači.
- N8 Je to webová stránka. Na iPhonu jde ze Safari přidat na plochu a pak se chová jako aplikace: vlastní ikona a název, celá obrazovka bez lišty prohlížeče, přihlášení vydrží, focení otevře fotoaparát. Nic z toho nesmí být podmínkou, v běžném Safari funguje vše také.

## Další verze

- 0.2: recepty ze surovin, hledání v Open Food Facts (data držet odděleně kvůli ODbL), čárové kódy.
- 0.3: podrobnější statistiky. Pitný režim a aktivity jen když se ukáže, že chybí; s hlídáním tuku nesouvisí.
