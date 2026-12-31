# Zkratky v iPhonu

Aplikace Zkratky je v každém iPhonu. Zkratka je seznam kroků, které telefon udělá
za tebe. Tady jsou čtyři:

- **Jídlo**: vyfotíš jídlo, nebo pošleš hotovou fotku ze Sdílet, a za chvíli přijde
  oznámení, třeba „Oběd: Kuře s rýží, 6 až 8 g tuku. V pohodě. Dnes zbývá 21 g tuku.“
- **Můžu tohle?**: stejná, jen se nic nezapíše a přijde rada.
- **Váha ze Zdraví**: váha z aplikace Zdraví se sama zapíše do deníku.
- **Připomínka**: když oběd nebo večeře v deníku chybí, telefon se večer ozve.

Bez zkratek funguje v aplikaci všechno dál. První zkratka zabere asi čtvrt hodiny,
druhá vznikne kopií během chvilky.

Názvy v uvozovkách jsou přesné názvy z českých Zkratek verze 27.2. Kde je hvězdička\*,
název nebo místo jsme na telefonu neověřili a může se trochu lišit.

## 1. Klíč

Zkratka se neumí přihlásit heslem, místo něj má osobní klíč.

1. Otevři v iPhonu svůj deník a v něm Nastavení, Rychlý zápis z iPhonu.
2. Vytvoř klíč, pojmenuj ho třeba „Telefon“ a zkopíruj ho. **Podruhé ho neuvidíš.**
   Když se ztratí, zruš ho a vytvoř nový.
3. Adresu deníku zkopíruješ tamtéž z kroku 1 v návodu. Je bez lomítka na konci:
   `https://food.example.com`

Klíčem jde jen zapsat jídlo a váhu, zeptat se a zjistit dnešní součet a kolik zbývá.
Jednotlivá jídla s ním nikdo nepřečte. I tak ho nikomu neposílej, a **neposílej ani hotovou zkratku**, klíč je
uvnitř.

## 2. Jak se zkratka staví

- Otevři Zkratky a klepni vpravo nahoře na plus\*. Nabídku „Popsat zkratku“ nech být.
- Dole je hledání akcí. Napiš název akce, klepni na ni a ona se přidá na konec. Pořadí
  změníš podržením a přetažením.
- Modrá slova v akci jsou místa k vyplnění. Klepni na ně.
- **Proměnná** je výsledek dřívějšího kroku. Když návod říká „vlož proměnnou Klíč“,
  klepni do políčka a vyber ji nad klávesnicí, nebo zvol „Vybrat proměnnou“. Nepiš její
  název rukou, to by byl jen text.
- „Nastavit proměnnou“ si hodnotu vezme sama z kroku těsně nad sebou. Stačí napsat název.
- Některé volby se ukážou až po klepnutí na šipku na konci akce.

## 3. Zkratka „Jídlo“

Nahoře klepni na název a zkratku přejmenuj na **Jídlo**.

### Adresa a klíč

| | Akce | Co v ní nastavit |
|---|---|---|
| 1 | „Zpráva“ | napiš adresu deníku, např. `https://food.example.com` |
| 2 | „Nastavit proměnnou“ | název `Adresa` |
| 3 | „Zpráva“ | vlož klíč |
| 4 | „Nastavit proměnnou“ | název `Klíč` |

„Zpráva“ je akce, která jen drží text, nic neposílá. V angličtině se jmenuje Text.

### Fotka ze Sdílet, nebo z fotoaparátu

Nejdřív povol Sdílet: klepni na ⓘ (Podrobnosti) a zapni „Zobrazit na listu sdílení“.
Nahoře ve zkratce přibude „Přijmout vstup typu … ze zdroje: List sdílení“. Klepni na typ
a nech zapnuté jen „Obrázky“. U „Pokud není k dispozici vstup“ nech „Pokračovat“.

| | Akce | Co v ní nastavit |
|---|---|---|
| 5 | „Když“ | „Vstup zkratky“ „obsahuje libovolnou hodnotu“ |
| 6 | „Nastavit proměnnou“ | název `Fotky`, hodnota „Vstup zkratky“ |
| | „Jinak“ | přidalo se samo |
| 7 | „Pořídit fotku“ | „Zadní“ fotoaparát, 1 fotka |
| 8 | „Uložit do Fotek“ | „Fotka“ z kroku 7 |
| 9 | „Nastavit proměnnou“ | název `Fotky`, hodnota „Fotka“ z kroku 7 |
| | „Konec části Když“ | přidalo se samo |

Krok 8 je pojistka. Když zrovna není signál, fotka zůstane ve Fotkách a pošleš ji
později ze Sdílet.

### Zmenšení

Přidej „Opakovat se všemi položkami“ s proměnnou `Fotky`. Všechno další patří dovnitř,
mezi začátek a konec opakování. Víc sdílených fotek se tak pošle jedna po druhé, každá
jako jedno jídlo.

| | Akce | Co v ní nastavit |
|---|---|---|
| 10 | „Formátovat datum“ | vlož „Položka opakování“, klepni na ni a vyber „Datum pořízení“. „Formát data“: „ISO 8601“, zapni „Včetně času podle ISO 8601“ |
| 11 | „Změnit velikost obrázku“ | „Položka opakování“, „delší strany“, `1280` |
| 12 | „Převést obrázek“ | „Obrázek v nové velikosti“ do formátu JPEG, „Kvalita“ asi 70 %, „Zachovat metadata“ vypnout |
| 13 | „Zpracovat kód Base64“ | „Kódování“, „Převedený obrázek“ |
| 14 | „Nastavit proměnnou“ | název `Velká` |
| 15 | „Změnit velikost obrázku“ | znovu „Položka opakování“, „delší strany“, `320` |
| 16 | „Převést obrázek“ | jako v kroku 12, „Kvalita“ asi 50 % |
| 17 | „Zpracovat kód Base64“ | „Kódování“, „Převedený obrázek“ z kroku 16 |
| 18 | „Nastavit proměnnou“ | název `Malá` |

Vypnutá metadata znamenají, že s fotkou neodejde místo, kde vznikla.

### Odeslání

**Krok 19, „Načíst obsah URL“.** Do adresy vlož proměnnou `Adresa` a hned za ni bez mezery
napiš `/api/quick/meal`. Rozbal akci šipkou a nastav:

- „Metoda“: `POST`
- „Záhlaví“: přidej jednu hlavičku. Klíč je `Authorization`, hodnota je slovo `Bearer`,
  **mezera** a proměnná `Klíč`.
- „Tělo požadavku“: „JSON“. Přidej tři pole, všechna typu „Text“:

| Klíč | Text |
|---|---|
| `photo` | proměnná `Velká` |
| `thumb` | proměnná `Malá` |
| `taken` | „Naformátované datum“ z kroku 10 |

Názvy `photo`, `thumb`, `taken` a `Authorization` piš přesně takhle, malými a velkými
písmeny. Pozor na automatické opravy a na velké písmeno na začátku.

### Odpověď

Server odpovídá vždycky větou v poli `message`, i když něco odmítne. Stačí ji ukázat.

| | Akce | Co v ní nastavit |
|---|---|---|
| 20 | „Načíst slovník ze vstupu“ | „Obsah URL“ |
| 21 | „Načíst hodnotu ze slovníku“ | „Hodnota“, klíč `message`, slovník z kroku 20 |
| 22 | „Zobrazit oznámení“ | „Hodnota ze slovníku“ |

### První spuštění

Klepni dole na trojúhelník\*. Telefon se postupně zeptá, jestli smí zkratka použít
fotoaparát, uložit do Fotek, připojit se k tvé adrese a zobrazovat oznámení. U všeho dej
„Povolit“ nebo „Povolit vždy“. Udělej to teď a s odemknutým telefonem, na zamčeném se
ptát nemůže.

Odpověď chodí za pár sekund, nejpozději asi za 20. Když je rozbor delší, přijde „Oběd je
zapsaný, hodnoty se ještě počítají.“ a výsledek najdeš v deníku.

### Kam si ji dát

- **Sdílet:** ve Fotkách vyber fotku, klepni na Sdílet a v seznamu dole na Jídlo. Když
  fotku posíláš později, zapíše se na čas, kdy vznikla. Starší než týden zkratkou nejde.
  U jídla z jiného dne přijde jen odhad, bez hodnocení a zbytku dne.
- **Akční tlačítko** (iPhony, které ho mají): Nastavení, „Akční tlačítko“, přejeď na
  „Zkratka“, klepni na nabídku pod ní a vyber Jídlo. Pak stačí tlačítko podržet.
- **Plocha:** ⓘ, „Přidat na plochu“.

Zkratka může deník také jen otevřít na určité stránce, akcí „Otevřít URL“\*: `https://food.example.com/#/again`
je Znovu, `#/suggestions` Co si dát, `#/overview` Přehled a `#/overview/weight` Váha. Klíč k tomu není potřeba.
Starší české adresy (`#/znovu`, `#/co-si-dat`, `#/prehled`, `#/prehled/vaha`) fungují dál, hotovou zkratku měnit nemusíš.

Na zamčeném telefonu povolíš zkratku v „Upravit“, ⓘ, „Soukromí“, „Povolit spouštění při
uzamčení“. Fotoaparát nebo Fotky si ale odemknutí stejně můžou vyžádat\*.

## 4. Zkratka „Můžu tohle?“

1. V seznamu zkratek podrž prst na Jídle a zvol „Duplikovat“. Kopii přejmenuj na
   **Můžu tohle?**.
2. V kroku 19 změň konec adresy z `/api/quick/meal` na `/api/quick/question`.
3. Tamtéž smaž pole `taken`, dotaz žádný čas nemá.
4. Krok 8, uložení do Fotek, můžeš vynechat.

Vyfotit jde jídlo i celý jídelní lístek. Přijde rada k tomu, co se hodí nejlíp, ostatní
jídla jsou v aplikaci. Do deníku se nic nezapíše.

## 5. Zkratka „Váha ze Zdraví“

Hodí se, když váha posílá měření do aplikace Zdraví.

Kroky 1 až 4 (adresa a klíč) jsou stejné jako u Jídla. Duplikuj Jídlo, přejmenuj kopii,
vypni v ní „Zobrazit na listu sdílení“, smaž všechno od kroku 5 dolů a doplň tohle:

| | Akce | Co v ní nastavit |
|---|---|---|
| 5 | „Hledat vzorky zdravotních dat“ | „Typ“ je „Váha“. „Seřadit podle“: „Datum začátku“, „Pořadí“: „Od nejnovějších“. Zapni „Omezit“ a dej 1. „Jednotky“, jestli je akce nabídne: kg |
| 6 | „Formátovat datum“ | „Vzorky zdravotních dat“, klepni na ně a vyber „Datum začátku“. „ISO 8601“ i s časem jako v kroku 10 u Jídla |
| 7 | „Načíst obsah URL“ | proměnná `Adresa` a za ni `/api/quick/weight` |

V kroku 7 je „Metoda“ `PUT`, „Záhlaví“ stejné jako u Jídla a „Tělo požadavku“ „JSON“ se
dvěma poli typu „Text“:

| Klíč | Text |
|---|---|
| `kg` | „Vzorky zdravotních dat“, klepni na ně a vyber „Hodnota“ |
| `date` | „Naformátované datum“ |

Pak přidej odpověď, stejnou jako kroky 20 až 22 u Jídla. Při prvním spuštění povol čtení váhy ze
Zdraví.

Váha v deníku se nikdy nepřepíše: když už ten den nějaká je, přijde „Pro dnešek už je
váha zapsaná.“ Kolik to je, uvidíš jen v aplikaci. Váhu, která je o dost jiná než obvykle nebo
starší než týden, zkratka nezapíše, tu zadej v aplikaci.
Desetiny s čárkou i s tečkou jsou v pořádku, libry ne.

### Ať běží sama

Od verze 27 je automatizace součástí zkratky, ne zvláštní seznam.

1. Otevři zkratku Váha ze Zdraví a klepni na „Upravit“.
2. V nabídce akcí vyber skupinu „Automatizace“ a v ní jedno z toho:
   - **„Denní doba“**, třeba každý den v 8:00. Spolehlivější a doporučené.
   - **Aplikace**: při zavření aplikace, kterou má tvoje váha.
3. Spouštěč se objeví úplně nahoře. Zvol u něj „Spustit okamžitě“, ne „Spustit po
   potvrzení“\*.
4. Povol „Povolit spouštění při uzamčení“ (ⓘ, „Soukromí“).

Data ze Zdraví jsou na zamčeném telefonu zašifrovaná. Zvol proto dobu, kdy telefon držíš
v ruce. U zavření aplikace nejdřív přejdi na plochu a teprve pak telefon zamkni: ve
verzi 27.2.1 někteří lidé hlásí, že se při zamčení rovnou z aplikace automatizace
nespustí.

## 6. Zkratka „Připomínka“

V určenou dobu se zeptá deníku a oznámení ukáže, když oběd nebo večeře chybí. Nic
nezapisuje.

Kroky 1 až 4 (adresa a klíč) jsou stejné jako u Jídla. Duplikuj Jídlo, přejmenuj kopii na
**Připomínka**, vypni v ní „Zobrazit na listu sdílení“, smaž všechno od kroku 5 dolů a
doplň tohle:

| | Akce | Co v ní nastavit |
|---|---|---|
| 5 | „Načíst obsah URL“ | proměnná `Adresa` a za ni `/api/quick/today`. „Metoda“ `GET`, „Záhlaví“ stejné jako u Jídla |
| 6 | „Načíst slovník ze vstupu“ | „Obsah URL“ |
| 7 | „Načíst hodnotu ze slovníku“ | „Hodnota“, klíč `remind`, slovník z kroku 6 |
| 8 | „Když“ | „Hodnota ze slovníku“ „obsahuje libovolnou hodnotu“ |
| 9 | „Zobrazit oznámení“ | „Hodnota ze slovníku“ |

Krok 9 patří dovnitř, mezi „Když“ a „Jinak“. Pod „Jinak“ nech prázdno. `remind` piš malými
písmeny.

Přijde třeba „Večeře dnes ještě není zapsaná. Dnes zbývá 12 g tuku.“

### Kdy se ozve

- Oběd deník postrádá od 15:00, večeři od 20:00. Dřív nepřijde nic.
- Snídani a svačiny nehlídá.
- Když ten den není zapsané vůbec nic, nepřijde nic. Deník to bere tak, že ho ten den
  nepoužíváš.
- Když klíč přestane platit nebo deník zkratku odmítne z jiného důvodu, ozve se taky a řekne
  proč. Mlčení tedy neznamená, že klíč skončil.
- Když se zkratka k deníku nedostane, místo připomínky může přijít chyba telefonu.

### Ať běží sama

1. Otevři zkratku Připomínka a klepni na „Upravit“.
2. V nabídce akcí vyber skupinu „Automatizace“ a v ní „Denní doba“.
3. Nastav čas po osmé večer, třeba 20:30, a u „Opakovat“ zvol „Denně“\*.
4. Zvol „Spustit okamžitě“, ne „Spustit po potvrzení“\*.
5. Zapni „Povolit spouštění při uzamčení“ (ⓘ, „Soukromí“).

Na oběd přidej stejným způsobem druhou „Denní dobu“, třeba 15:30. Kdyby to v jedné zkratce
nešlo\*, Připomínku duplikuj a druhý čas dej kopii.

Vyzkoušej ji hned a s odemčeným telefonem: spusť ji trojúhelníkem a všechno povol. Když nic
nechybí, neukáže se nic. Že se k deníku dostala, poznáš v něm: Nastavení, Rychlý zápis
z iPhonu, u klíče je, kdy byl naposledy použitý.

Když není co připomenout, deník pole `remind` vůbec nepošle. Že „obsahuje libovolnou
hodnotu“ pak neplatí a oznámení nepřijde, jsme na telefonu neověřili\*.

## 7. Když to nefunguje

Nejdřív se podívej do Nastavení deníku, kdy byl klíč naposledy použitý. Pořád nikdy?
Zkratka se k serveru nedostala nebo má špatný klíč.

| Co se ukáže | Co s tím |
|---|---|
| „Klíč už neplatí. V aplikaci v Nastavení vytvoř nový.“ | Klíč je zrušený, neúplný nebo chybí `Bearer` a mezera před ním. Změna hesla ruší všechny klíče, odpojení Googlu taky. |
| „Příliš mnoho pokusů…“ | Přišlo moc špatných klíčů. Oprav klíč a chvíli počkej. |
| „Tuhle adresu aplikace nezná…“, prázdné oznámení nebo chyba telefonu u kroku 19, 20 či 21 | Odpověděl někdo jiný než deník, nebo je špatně adresa. Zkontroluj krok 1, konec adresy v kroku 19 a „Metodu“: u jídla a dotazu `POST`, u váhy `PUT`, u připomínky `GET`. |
| „Přidej fotku nebo napiš, co to je.“ | Pole `photo` je prázdné. V kroku 14 a v těle požadavku musí být proměnná, ne slovo. |
| „Zkratka poslala fotku bez náhledu…“ | Totéž u pole `thumb` a kroku 18. |
| „Fotka není v pořádku…“, „Fotka ze zkratky nedorazila celá…“ | Zkontroluj, že kroky 12 a 16 převádějí do JPEG a kroky 13 a 17 mají „Kódování“, ne „Dekódování“. |
| „Fotka je příliš velká…“ | Sniž v kroku 12 „Kvalitu“, u náhledu v kroku 16. Zkontroluj 1280 a 320. |
| „Datu ze zkratky nerozumím…“ | Krok 10: „ISO 8601“ a zapnutý čas. |
| „Fotka je starší než týden…“, „Váha je starší než týden…“ | Zapiš ji v aplikaci. U váhy zkontroluj i krok 5, jestli bere tu nejnovější. |
| „Dnes už přišlo moc neobvyklých vah…“ | Po třech neobvyklých váhách zkratka do zítřka žádnou nezapíše. Zapiš ji v aplikaci. |
| „Váze ze zkratky nerozumím…“ | Pole `kg` je prázdné nebo v librách. V aplikaci Zdraví přepni jednotku na kg a povol Zkratkám čtení váhy. |
| „Rozbor není zapnutý…“ | To musí spravit správce serveru. |
| Hláška telefonu, že se nejde připojit | Není signál, nebo je deník jen v domácí síti či přes VPN. Fotka je ve Fotkách, pošli ji později ze Sdílet. U domácí sítě povol Zkratkám v Nastavení, Soukromí a zabezpečení, Místní síť\*. |
| Hláška telefonu, že vypršel čas | Jídlo je nejspíš zapsané, podívej se do deníku. |
| Neukáže se nic | Nastavení, Oznámení, Zkratky: povol oznámení. Vypnuté je mívá i režim soustředění. |
| Připomínka nechodí | Před 15:00, před 20:00 a v den bez jediného zápisu nepřijde. Jinak se podívej, kdy byl klíč naposledy použitý (Nastavení, Rychlý zápis z iPhonu). Nesedí to s časem připomínky? Automatizace neběží, čeká na potvrzení, nebo se k deníku nedostala. Sedí to? Zkontroluj `remind` v kroku 7. |
| Připomínka chodí prázdná, i když nic nechybí | V kroku 8 musí být „Hodnota ze slovníku“ z kroku 7, ne slovník ani „Obsah URL“. |
| Fotka je v deníku na boku | Kroky 11 a 12 mají být v tomhle pořadí. Když to nepomůže, foť na šířku. Odhadu otočení většinou nevadí. |

Poslat tutéž fotku znovu je bezpečné: stejná fotka je v deníku jen jednou. Kdyby se
výjimečně objevila dvakrát, jedno jídlo smaž.

Jestli je chyba ve zkratce, nebo na serveru, zjistí provozovatel serveru z počítače. Tohle
pošle fotku stejně jako zkratka a vypíše, co by bylo v oznámení:

```sh
export FOOD_SHORTCUT_KEY=...
python3 tools/try-shortcut.py https://food.example.com meal fotka.jpg
```

## 8. Soukromí a zrušení klíče

- **Zrušit klíč:** v deníku Nastavení, Rychlý zápis z iPhonu, u klíče Zrušit. Přestane
  platit hned, zapsaná jídla zůstanou.
- **Ztracený telefon nebo někomu poslaná zkratka:** zruš klíč z jiného zařízení. Všechny
  klíče naráz zruší změna hesla (kde se přihlašuje jen přes Google, výměna připojeného účtu Googlu), nebo v Nastavení Odhlásit ostatní zařízení, když tam zrušení klíčů zapneš.
- **Nový telefon:** zkratky se přenesou přes iCloud i s klíčem. Na zkratky v každém
  zařízení je lepší vlastní klíč, jde pak zrušit zvlášť. Klíčů může být pět.
- **Zamčená obrazovka:** oznámení s jídlem na ní může být vidět. Skryješ ho v Nastavení,
  Oznámení, Zkratky, Náhledy\*.
