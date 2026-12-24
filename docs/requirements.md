# food: zadání první verze

Self-hosted jídelníček pro několik lidí. Jídlo se zapisuje hlavně tak, že ho
člověk vyfotí; hodnoty odhadne Claude a člověk je potvrdí nebo opraví.
Repozitář je veřejný: žádná osobní data, adresy ani hesla, ukázky jen vymyšlené.

## Účty (U)

- U1 Přihlášení jménem a heslem, zařízení zůstává přihlášené. Bez veřejné registrace.
- U2 Prvního správce založí jednorázový kód, který aplikace při prázdné databázi vypíše do logu.
- U3 Správce zakládá účty, nastavuje nové heslo, blokuje a odblokuje. Poslední aktivní správce se nedá zablokovat ani zbavit role. Nového správce a nové heslo cizímu účtu potvrdí svým heslem (a kódem, má-li druhý krok), odemčený telefon na to nestačí. V režimu jen s Googlem to platí, jen když má druhý krok: samotná cesta přes Google odemčený telefon neodhalí (viz G4 a Návrh 5).
- U4 Každý si mění vlastní heslo. Změna, reset i zablokování odhlásí ostatní zařízení toho účtu, a odhlásit je jde i samo v Nastavení.
- U5 Jídelníček, fotky, váha, profil a export vidí jen vlastník, ani správce ne.
- U6 Kdo chce, zapne si druhý krok přihlášení: po správném hesle šestimístný kód z aplikace v telefonu (TOTP), každý platí jednou. Výchozí je vypnuto. Zapne se až po prvním správném kódu, k němu osm záložních kódů na jedno použití. Zařízení, které jednou prošlo, se dál neptá. Dokud nikdo nepotvrdí, že záložní kódy má, aplikace chce nové. Rozdělané zapnutí končí po 15 minutách a změnou hesla. Vypnutí a nové záložní kódy chtějí heslo i kód. Jinak ho vypne jen jiný správce novým heslem nebo příkaz na serveru.

## Zápis jídla (Z)

- Z1 Fotka z telefonu (foťák nebo galerie), zmenšená už v telefonu na 1280 px a zbavená metadat, k ní nepovinná poznámka o jedné až dvou větách.
- Z2 Totéž jen textem, bez fotky („dva rohlíky s máslem“).
- Z3 Výsledek: položky s názvem, gramy, energií, bílkovinami, sacharidy, tuky a vlákninou, u tuku i horní odhad. Uložený záznam je hned v jídelníčku, opravuje se jedním klepnutím.
- Z4 Rozbor běží na serveru na pozadí. Zamčený telefon, výpadek sítě ani restart serveru nesmí jídlo ztratit ani poslat dvakrát.
- Z5 Nejvýš jedna doplňující otázka, jen když odpověď výrazně změní výsledek. Dá se přeskočit a záznam platí i bez odpovědi.
- Z6 „Zkusit přesněji“ pošle stejný vstup silnějšímu modelu.
- Z7 Fotka obalu s tabulkou hodnot: hodnoty se přečtou a výrobek se nabídne k uložení mezi vlastní potraviny. U načteného čárového kódu se po vyfocení tabulky přečtené hodnoty jen jednou zkontrolují a jedním klepnutím se výrobek uloží i zapíše. Hodnoty z obalu jde uložit i bez signálu, odešlou se samy před jídlem, které na nich závisí.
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
- D2 U každého jídla stupeň v pohodě / opatrně / radši ne a krátký důvod. Stupeň počítá aplikace z tuku a z příznaků, které vrátí rozbor (smažené, tučné maso, smetana, alkohol, ostré, nadýmavé). Limit na jídlo platí pro celé jídlo: k tuku se přičte i to, co už ten den bylo u stejného jídla (polévka před hlavním chodem). Jídlo s nejvýš 1 g tuku (jablko, čaj) se posuzuje jen samo, součet jídla ani dne mu stupeň nezhorší.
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

## Štíhlá linie (L)

Druhý cíl vedle tuku, zapíná se záměrem „zhubnout“. Tuk zůstává na obrazovce první.

- L1 Tempo si člověk vybere: 0,25 nebo 0,5 kg týdně (výchozí 0,25), rychlejší aplikace nenabízí. Energie nikdy neklesne pod bezpečné minimum a tuk se kvůli hubnutí nesnižuje pod nejnižší rozumné množství.
- L2 Váha jako trend: vyhlazená křivka a změna za týden, ne skok ze dne na den. Cílová váha a odhad, kdy na ni člověk dojde, jako rozmezí.
- L3 Na obrazovce dne je hned pod tukem „zbývá X kcal“. „Můžu tohle?“ řekne i dopad na energii.
- L4 Týdenní bilance: vydatnější den se posuzuje v rámci týdne, aplikace nekárá a nevyzývá k hladovění. Příliš málo jídla několik dní po sobě připomene.
- L5 Dost bílkovin a vlákniny: při hubnutí vyšší cíl bílkovin podle váhy.
- L6 „Co si dát“: z vlastních častých jídel ta, která se dnes vejdou do tuku i energie. U těch, která se nevejdou, řekne proč: limit na jídlo, tuk zbývající na den, nebo energie. Bez volání modelu.
- L7 Skutečná potřeba energie: po třech týdnech zápisů a vážení aplikace navrhne upravený cíl podle toho, co se s váhou opravdu děje. Změnu potvrzuje člověk.
- L8 Týdenní shrnutí: kolik dní se vešlo do tuku a energie, trend váhy, odkud byl tuk a jedna konkrétní výměna.
- L9 Potíže po jídle: jedním klepnutím „nesedlo mi to“. Po čase je vidět, která jídla se opakují, a je to i v exportu pro lékaře.

## Méně práce (M)

- M1 „Moje jídlo“: jídlo z deníku si jde uložit a příště zapsat jedním klepnutím, i po částech („zbylo na zítra“). Kopie i na víc dní najednou.
- M2 Pamatuje si opravy: opravené hodnoty stejného jídla nabídne příště server. Model nic navíc nedostává, každý rozbor zůstává samostatný.
- M3 Oprava jednou větou („bylo to na másle, snědl jsem půl“) u zapsaného jídla, nepovinná.
- M4 Podezřelá jídla k potížím (L9): co se opakuje, s počtem případů a bez tvrzení o diagnóze.
- M5 Tisknutelná zpráva pro lékaře: tuk, váha a potíže za zvolené období.
- M6 Připomínka: nejvýš jedna denně, vypnutá, dokud ji člověk nezapne, jen u ikony na ploše.
- M7 Čárový kód ve stejném foťáku, hodnoty z Open Food Facts nebo z vlastních potravin.
- M8 Volitelně nasycené tuky, cukry a sůl.

## Recepty (R)

Hrnec se uvaří jednou a jí se několikrát. Každý talíř z něj nemá být nový odhad.

- R1 Recept je „moje jídlo“ (M1) na víc porcí, ne nová věc vedle něj: stejný seznam, stejné zapsání jedním klepnutím, stejné návrhy. Má navíc počet porcí a nepovinnou hmotnost hotového jídla. Suroviny jsou položky jako v záznamu: ručně, z vlastní potraviny, podle čárového kódu nebo odhadnuté.
- R2 Hodnoty na porci a na 100 g hotového jídla, včetně horního odhadu tuku. Vyvařená nebo nasáklá voda mění hmotnost, nikdy hodnoty. Bez zvážení hotového jídla se jí jen po porcích, aplikace gramy neodhaduje ani nesčítá ze surovin.
- R3 Neznámé zůstává neznámé: surovina, u které hodnoty nejde zjistit, zůstane u receptu i u snědeného záznamu pod svým jménem, aby šla doplnit později. Recept ani záznam s ní nikdy nevypadají jako úplné: součty, vhodnost (nejlépe „opatrně“) i lehčí verze říkají, že část chybí, a aplikace netvrdí, že se vejdou. Sůl, koření, bylinky a voda neznámé nejsou, mají nuly.
- R4 Založení s nejmenší námahou: z věty nebo vloženého textu („300 g kuřecích prsou, 2 lžíce oleje, 200 g rýže, pro 4“), z fotky receptu, nebo ze záznamu v deníku. Rozbor jde stejnou cestou jako jídlo (Z4, Z8, N4). Vznikne návrh, uloží se, až ho člověk potvrdí nebo opraví.
- R5 Jídlo z receptu: porce, jejich část i násobek, nebo gramy. Před zapsáním je vidět vhodnost a dopad na den jako u dotazu (Q2, O2). Ze seznamu „Znovu“ se jedním klepnutím zapíše tolik co minule; s neznámou surovinou nebo s tukem nad limit na jídlo se nejdřív ukáže vhodnost. Zápis je obyčejný záznam s vlastní kopií hodnot (Z12), opakovaný požadavek ho nezapíše dvakrát.
- R6 Lehčí verze: která surovina přináší nejvíc tuku a kolik by měla porce bez ní nebo s polovinou. Počítá aplikace, ne model.
- R7 Vlastní jídla a recepty jsou v exportu JSON.

Nechceme: odznaky a série, skóre člověka, půst, fotky a odhady postavy, chat s modelem nad historií, reklamy.

## Přihlášení přes Google (G)

Aby aplikace dostupná z internetu nemusela mít vlastní hesla. Zapíná ho ten, kdo aplikaci provozuje, proměnnými prostředí; bez nich je vše jako dřív.

- G1 S `FOOD_GOOGLE_CLIENT_ID` a `FOOD_GOOGLE_CLIENT_SECRET` je na přihlášení i tlačítko „Přihlásit se přes Google“. S `FOOD_LOGIN=google` je to jediná cesta: přihlášení heslem, jeho změnu i reset, založení účtu s heslem a zapínání druhého kroku server odmítne, i když si o to někdo řekne bez stránky. Na stránkách pro ně není místo. Přihlášení, která vznikla heslem, při prvním startu skončí, protože heslo mohl znát i někdo jiný; přihlášení přes Google zůstanou.
- G2 Dovnitř smí jen účet, který v aplikaci už je a Google má přiřazený. Sám nevznikne nikdy. Cizí účet dostane jednu klidnou větu, pořád stejnou, takže se nedozví, kdo tu účet má.
- G3 Google k účtu přiřadí jeho vlastník v Nastavení, nebo správce napsáním e-mailu. E-mail je jen pozvánka na první přihlášení, platí 14 dní: platí jen ověřený (`email_verified`), bez ohledu na velikost písmen. Tím přihlášením se účet sváže s neměnným `sub` a e-mail je dál jen popisek. Změněný nebo znovu použitý e-mail proto cizí účet neotevře.
- G4 Připojení, odpojení, napsání e-mailu k účtu a totéž, co chce potvrzení správce jinde, chce nový důkaz totožnosti, ne jen přihlášené zařízení. S hesly je to heslo a případně kód. V režimu jen s Googlem je to nové kolečko přes Google, stejný `sub`, platné pár minut jen pro tuhle relaci. Každé přiřazení i odebrání je v logu. Připojený účet s datem je vidět v Nastavení i při změně hesla, kde jde rovnou odpojit, protože ho mohl přidat ten, kdo znal staré heslo. Heslo nastavené správcem nebo příkazem Google odpojí.
- G5 Nezamknout se: aplikace při startu do logu a na stránku řekne, když se v režimu jen s Googlem ještě žádný správce přes Google nepřihlásil (pouhá pozvánka se nepočítá), a posledního takového nedovolí odpojit, zablokovat ani zbavit role. Příkaz `food google` v kontejneru vypíše, kdo se může přihlásit, `food google JMÉNO E-MAIL` přiřadí e-mail účtu.
- G6 První správce v režimu jen s Googlem: jednorázový kód z logu (U2) a jméno, pak Google. Žádné heslo nevznikne.
- G7 Po přihlášení přes Google se aplikace na vlastní druhý krok (U6) neptá, ten patří Googlu. Obrazovky to říkají.
- G8 Google neodpovídá: do deseti vteřin srozumitelná věta a jde to zkusit znovu. Kdo je přihlášený, nic nepozná, aplikace Google jindy nepotřebuje.
- G9 Zápisy, které čekají na signál, přihlášení přežijí a odešlou se jen jako jejich autor.

Návrh:

1. OpenID Connect, authorization code s PKCE (S256), rozsah jen `openid email`. Adresy Googlu jsou v programu, ne z internetu.
2. Pokus o přihlášení nemá na serveru žádnou paměť, protože ho může začít kdokoli. Prohlížeč dostane cookie (`__Host-`, `HttpOnly`, `Lax`, 15 minut) s náhodným tajemstvím, účelem a pečetí HMAC klíčem, který vznikl při startu aplikace. `state`, `nonce` a ověřovací řetězec PKCE se z tajemství odvozují jednosměrně. Použité pokusy si server chvíli pamatuje, v omezeném počtu, takže druhý návrat se stejným `state` neprojde. Dvě okna téhož prohlížeče sdílejí jeden pokus.
3. Google vrací prohlížeč na `https://JMÉNO/google`, kde jméno je z `FOOD_PUBLIC_HOST`. Je to stránka aplikace: kód hned odstraní z adresy a pošle ho serveru vlastním požadavkem `POST`. Díky tomu dorazí i cookie přihlášení se `SameSite=Strict`, platí kontrola `Origin`, návrat sám nic nemění a cizí odkaz s cizím kódem narazí na chybějící cookie. Service worker tu adresu nezná.
4. ID token server převezme přímo z adresy Googlu přes TLS, po předložení `client_secret`. Google pro ten případ kontrolu podpisu nevyžaduje, protože token neprošel nikým dalším, a každá kontrola navíc by znamenala stahovat další klíče a další knihovnu. Kontroluje se `iss`, `aud` (i `azp`), `exp`, `nonce` a pro pozvánku `email_verified`. Tokeny se neukládají a nic jiného se s nimi nedělá.
5. Důkaz totožnosti přes Google má mez: [Google vynucení nového přihlášení nepodporuje](https://developers.google.com/identity/siwg/security-bundle) a čas posledního přihlášení (`auth_time`) posílá jen ověřeným a zveřejněným aplikacím, které si ho zapnou. Aplikace proto o nové přihlášení žádá (`max_age=0`, v dokumentaci Googlu není, zbývá vyzkoušet), `auth_time` si vyžádá a starší než pár minut odmítne; když nepřijde, dokazuje kolečko jen to, že je v zařízení přihlášený správný účet Googlu. Kdo má zapnutý druhý krok, zadá navíc kód.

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

- 0.2: štíhlá linie L6 až L9, méně práce M1 až M5, hledání v Open Food Facts (data držet odděleně kvůli ODbL), čárové kódy.
- 0.3: připomínka a nasycené tuky, cukry a sůl (M6, M8), podrobnější statistiky. Pitný režim a aktivity jen když se ukáže, že chybí; s hlídáním tuku nesouvisí.
- 0.6: recepty (R).
