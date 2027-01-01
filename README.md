# food

*A small self-hosted food diary for a few people: take a photo of a meal, Claude
estimates its nutrition, you confirm or correct it. One Rust binary with SQLite, a
mobile web UI in Czech. MIT licensed.*

Jídelníček pro několik lidí, který běží na vlastním serveru. Ve vývoji.

- Jídlo se vyfotí nebo popíše jednou větou, hodnoty odhadne Claude.
- „Můžu tohle?“ posoudí jídlo nebo celý jídelní lístek dřív, než si člověk dá.
- Volitelně hlídá tuk při šetřící dietě. Je to orientační pomůcka, ne rada lékaře.
- Každý vidí jen svoje záznamy, správci se cizí neukazují. Může ale účtu nastavit nové přihlášení, a tak se do něj
  dostat.

Zadání je v [docs/requirements.md](docs/requirements.md), popis API v
[docs/api.md](docs/api.md), návod na Zkratky v iPhonu v [docs/zkratky.md](docs/zkratky.md).

## Stránky

Jsou to webové stránky pro telefon (navržené pro iPhone 16 Pro a 18 Pro),
fungují i na počítači. Na iPhonu je jde ze Safari přidat na plochu: Sdílet,
Přidat na plochu. Pak se otevírají na celou obrazovku.

Každá stránka má svou adresu, třeba `https://food.example.com/#/overview` (přehled), `#/settings` (nastavení)
nebo `#/again` (Znovu). Všechny jsou ve `web/js/routes.js`. Dřív byly česky (`#/prehled`, `#/nastaveni`); staré
adresy v záložkách, na ploše i ve Zkratkách fungují dál a otevřou tutéž stránku.

- **Den:** nahoře kolik tuku dnes zbývá a pod tím přehled snědeného: energie v kcal i kJ,
  bílkoviny, sacharidy, cukry, tuky a vláknina proti cíli. Klepnutím se rozbalí celá tabulka
  výživových hodnot dne. Dál posledních 28 dní a jídla od nejnovějšího, u každého tuk,
  energie, bílkoviny a sacharidy. Bez diety je nahoře energie. S cílem zhubnout je
  nad přehledem snědeného, kolik energie ještě zbývá.
- **Zápis:** Vyfotit a je zapsáno. Poznámku jde přidat hned u jídla a zápis chvíli vrátit.
  Fotka z galerie nebo jen text jsou pod tlačítkem Jinak. Fotka se zmenší už v telefonu.
  Víc fotek jednoho jídla (nejvýš 4, dohromady do 1,2 MB) je jeden záznam a jeden rozbor.
- **Znovu:** pod Jinak jsou jídla, která se v tuhle dobu jedí nejčastěji. Jedno
  klepnutí je zapíše bez modelu, porci jde změnit a zápis vrátit. Z jídla
  v deníku jde udělat vlastní jídlo, zkopírovat ho na jiné dny nebo si nechat
  zbytek na zítra. Jídlo jde složit i ručně, také z vlastních potravin, rohlík nebo
  vejce i na kusy. Když je v něm tuku nad limit na jídlo nebo na den, je to napsané
  už před uložením.
- **Co si dát:** pod Jinak, a když se něco z obvyklého vejde, i jako řádek pod dnešními
  jídly. Která z častých jídel se celá vejdou do zbytku dneška,
  s tukem a energií, zapsat jde klepnutím. Řekne i to, když se nevejde nic, kolik
  jídel vynechala a proč, a když některé dnešní jídlo ještě nemá hodnoty.
- **Recepty:** hrnec se uvaří jednou a jí několikrát. Z věty, vloženého textu nebo
  fotky receptu vznikne návrh, po potvrzení je mezi vlastními jídly a zapisuje se po
  porcích, nebo po zvážení hotového jídla i na gramy. Před zapsáním ukáže vhodnost a
  surovinu, která přináší nejvíc tuku. Co nejde určit, zůstane označené jako neznámé.
- **Můžu tohle?:** fotka jídla nebo jídelního lístku, případně text. Odpověď
  začíná slovem V pohodě, Opatrně nebo Radši ne, pak kolik tuku to je, kolik ho
  dnes zbude a jaká část porce se vejde. U lístku jsou jídla od nejvhodnějšího.
  Do jídelníčku se píše až po Dám si tohle a jde to vzít zpátky. Dotazy zůstanou
  30 dní (Jinak, Minulé dotazy).
- **Čárový kód:** když je na fotce, aplikace ho pozná už v telefonu a místo placeného
  rozboru ukáže výrobek: kolik, tuk, verdikt a kolik se vejde nejvýš. Jedním klepnutím
  se dá vrátit k rozboru fotky. Když je kód na fotce jen malý, zapíše se jídlo a výrobek jen nabídne. Pod Jinak se kód načte živě fotoaparátem nebo se opíšou
  čísla pod ním. Hodnoty jsou z Open Food Facts nebo z vlastních potravin; co chybí nebo
  nesedí, se doplní podle obalu, stačí vyfotit tabulku a zkontrolovat ji, a příště to kód najde. Kód v obrazu hledá telefon, fotka
  se kvůli němu nikam neposílá. Do Open Food Facts jdou od serveru jen číslice kódu a dá
  se to vypnout, viz [Nastavení](#nastavení).
- **Hledat:** pod Jinak a při ručním skládání jídla se jídlo najde podle názvu. Vlastní jídla
  a základní potraviny jsou vidět hned při psaní, výrobky podle názvu nebo značky až po klepnutí na
  Hledat výrobky: to pošle napsaná slova přes server do Open Food Facts. Nalezený výrobek se otevře
  a zapíše stejně jako po načtení kódu. Bez signálu se hledá jen v tom, co je v telefonu.
- **Bez signálu:** aplikace se otevře a jídlo, dotaz, načtený kód, váha, oprava větou
  i potíže se uloží. Zůstanou v telefonu, dokud je server nepotvrdí, a odešlou se samy, jakmile
  to jde a aplikace je otevřená. Dvakrát se nic nezapíše.
- **Jídlo:** nahoře energie, bílkoviny, sacharidy, cukry a tuky jídla a vedle celého dne s ním
  proti cíli. Dál z čeho se skládá, výživové hodnoty v pořadí jako na obalu (kJ i kcal, nasycené
  a nenasycené tuky, cukry, sůl) celkem i ve 100 g, co udělalo s dneškem, porce ½, 1, 1½ nebo 2,
  doplňující otázka, důkladnější rozbor, úprava položek, změna času a smazání.
  Když odhad nesedí, stačí ho opravit větou („bylo to na másle“), oprava se dá
  vrátit. Ručně opravené hodnoty si aplikace pamatuje a příště je u stejné věci
  nabídne, sama je nepoužije. Přehled a mazání je ve Vlastních potravinách.
- **Nesedlo mi to:** jedno klepnutí u jídla, když po něm bylo špatně. Jak moc, za jak
  dlouho a poznámka jsou nepovinné. Potíže bez jídla se zapisují pod Jinak.
- **Přehled:** průměry všech hodnot na den za týden, měsíc a čtvrt roku proti cíli,
  jen z celých dnů a s počtem, na kolika stojí, graf kterékoli z nich po dnech nebo
  týdnech, z čeho byla energie, jak pestré jídlo bylo podle skupin potravin, odkud
  byl tuk, váha s vyhlazenou čarou. Odhad, kdy bude cílová váha, je schválně
  široký a ukáže se až po šesti týdnech vážení. Váha se zapisuje tady nebo pod
  Jinak. Pod grafy je ohlédnutí za minulým týdnem: co se povedlo a jedna věc na zkoušku.
  Když zápisy a váha dlouho ukazují něco jiného než cíl energie, objeví se návrh
  nového, platí až po potvrzení. Co se opakuje před potížemi, je dole, a když tam něco je, pod váhou a vede k tomu řádek nahoře. Je to jen
  počet, může to být náhoda, a není to diagnóza.
- **Zpráva pro lékaře:** z Přehledu nebo z Nastavení, nejvýš 92 dní na bílém
  papíře k vytištění nebo uložení do PDF. Neúplné dny jsou označené.
- **Nastavení:** dieta s limity, cíl (zhubnout, držet, přibrat) s tempem 0,25 nebo
  0,5 kg týdně a ručními hodnotami, délka ruky, export do CSV a JSON (není
  to záloha, chybí v něm třeba fotky, profil a spotřeba AI), spotřeba AI, heslo, přihlášení přes Google,
  druhý krok přihlášení, odhlášení. Správce tu přidává účty, nastavuje nové heslo, blokuje a určuje denní limit rozborů. Účet se nedá smazat, jen
  zablokovat.
- **Spotřeba AI:** kolik rozborů a za kolik byl dnes, tento týden a měsíc, a zpátky po týdnech a měsících.
  Správce vidí v Účtech totéž u každého: poslední den použití, počet zapsaných dní a jídel, rozbory a jejich cenu,
  a kolik místa zabírá databáze. Co kdo jedl, se mu neukazuje.
- **Rozbory přes AI:** správce v Účtech u každého zvolí „Nejlevnější“ (`FOOD_MODEL` na všechno), „Levný“ (výchozí,
  „Zkusit přesněji“ počítá `FOOD_MODEL_PRECISE`) nebo „Vlastní“: Haiku, Sonnet nebo Opus a úsilí zvlášť pro
  jídlo, obal, „Můžu tohle?“ a jídelní lístek, recept a „Zkusit přesněji“, s odhadem ceny. Platí od dalšího rozboru.
- **Nápověda:** z Nastavení a z Jinak. Jak začít, co dělá které tlačítko (s hledáním),
  co odhaduje AI, co se zjišťuje na internetu, co je v databázi serveru a co kolik stojí.
  Funguje i bez signálu.
- **Nová verze:** načte se sama při otevření, dokud člověk na nic nesáhne. Jinak
  o ní řekne řádek na obrazovce dne.

Otevírání bez signálu potřebuje HTTPS (nebo `localhost`), jinak to prohlížeč
nedovolí.

## Instalace

Hotové image pro amd64 i arm64 jsou v `ghcr.io/kadledav/food`. Je potřeba Docker
s Compose a před aplikací reverzní proxy s HTTPS. Aplikace běží jako uživatel
`3103:3103`, bez práv navíc a se souborovým systémem jen pro čtení. Zapisuje pouze
do `/data`.

1. Připravte adresář pro data:

   ```sh
   sudo install -d -o 3103 -g 3103 -m 0750 /srv/food
   ```

2. Zkopírujte [deploy/docker-compose.example.yml](deploy/docker-compose.example.yml)
   jako `docker-compose.yml` a [deploy/.env.example](deploy/.env.example) jako `.env`.
   Doplňte verzi i s otiskem (digest) z poznámek k vydání, jméno serveru a klíč.
3. `docker compose up -d` a pak `docker compose logs food`, kde je kód pro první
   přihlášení.

**Adresář s daty musí být na místním disku serveru.** Databáze SQLite v režimu WAL
na NFS ani SMB spolehlivě nefunguje a může se poškodit. Patří na trvalý datový disk,
ne na systémový: třeba TrueNAS ho při aktualizaci nahradí. Tam použijte dataset
v poolu, např. `/mnt/tank/food`, a tu cestu všude místo `/srv/food`.

**Proxy v jiném kontejneru** se na port zveřejněný na `127.0.0.1` nedostane. Místo
`ports` dejte aplikaci do sítě proxy (v příkladu je to připravené v komentářích) a
proxy nasměrujte na `http://food:8080`.

**Traefik** ve výchozím nastavení utne nahrávání po 60 s, aplikace na pomalé síti
čeká až 180 s. Vstupnímu bodu (tady `websecure`) nastavte delší čas:
`--entryPoints.websecure.transport.respondingTimeouts.readTimeout=180s`

Adresář může patřit i někomu jinému, stačí, když do něj uživatel aplikace smí
zapisovat. Vlastníka adresáře aplikace nikdy nemění a cizích souborů si nevšímá.
Sahá jen na `food.sqlite` a soubory `food.sqlite-wal`, `food.sqlite-shm`,
`food.sqlite-lock` a `food.sqlite-cleaned` vedle něj, které vytváří čitelné jen pro sebe. Nad jednou databází smí
běžet jen jeden server: druhý se nespustí a do logu napíše proč. Hlídá to zámek, který
systém uvolní i po pádu, takže soubor `food.sqlite-lock`, který zůstane, ničemu nevadí. V `food.sqlite-cleaned` je čas posledního úklidu starých
fotek a dotazů: když je od něj na hodinách serveru víc než 14 dní, mohou jít špatně, a úklid
proto počká, než server poběží celkem 24 hodin. Po delší přestávce se tedy jen opozdí. Další možnosti:

```sh
# Sdílený adresář, do kterého smí skupina 3103
sudo chgrp 3103 /srv/food && sudo chmod 2770 /srv/food
# Právo jen pro uživatele aplikace, vlastník zůstane
sudo setfacl -m u:3103:rwx /srv/food
```

Jiného uživatele určí `user:` v Compose, také on musí mít právo zápisu. Při změně
uživatele je potřeba předat mu i stávající databázi:
`sudo sh -c 'chown UID:GID /srv/food/food.sqlite*'`. Když aplikace
zapisovat nemůže, skončí a do logu napíše cestu a číslo uživatele, kterému právo
chybí.

**Aktualizace:** nejdřív zálohujte, pak změňte verzi i otisk v Compose a spusťte
`docker compose up -d`. Databázi si nová verze při startu převede sama, buď celou, nebo
vůbec. Starší verze ji pak odmítne, takže návrat zpět znamená vrátit i zálohu.

**Záloha:** samotná kopie souboru za běhu nestačí, část dat je ve vedlejším souboru.
Buď za běhu použijte `sqlite3` na serveru:

```sh
sudo sh -c "umask 077; sqlite3 /srv/food/food.sqlite \"VACUUM INTO '/zaloha/food-$(date +%F-%H%M).sqlite'\""
```

Nebo aplikaci na chvíli zastavte a zkopírujte soubory. Spustí se znovu, i když se
kopie nepovede, takže si přečtěte, jestli příkaz nevypsal chybu:

```sh
docker compose stop && sudo sh -c 'umask 077; to=/zaloha/food-$(date +%F-%H%M); mkdir $to && cp /srv/food/food.sqlite* $to/'; docker compose start
```

Každou zálohu hned zkontrolujte, poškozenou poznáte jinak až při obnovení. Správná vypíše
jen `ok` (u kopie složky je soubor `food.sqlite` v ní):

```sh
sudo sqlite3 /zaloha/food-DATUM.sqlite "PRAGMA integrity_check"
```

Obnovení: zastavte aplikaci, smažte `food.sqlite*`, vraťte soubory ze zálohy (jeden
soubor ze `sqlite3` pod jménem `food.sqlite`), nastavte jim vlastníka `3103:3103` a
aplikaci spusťte. V záloze jsou fotky, údaje, otisky hesel, klíče druhého kroku
a e-maily účtů Googlu všech uživatelů. Číst ji smí jen root, nechte to tak.

## První spuštění

Dokud neexistuje žádný účet, aplikace při startu vypíše do logu jednorázový kód.
S ním se v prohlížeči založí první správce, ten pak zakládá ostatní.

Když správce zapomene heslo, nové mu vypíše tento příkaz, odhlásí ho všude, vypne mu
druhý krok přihlášení a odpojí Google:

```sh
docker compose exec food /food reset-password JMÉNO
```

Zablokovaný účet tím i odblokuje. Když někdo správci vzal i roli, přidejte na konec `--admin`:
účet bude zase spravovat ostatní. Co příkaz udělal, vypíše.

**Dostal se někdo cizí do účtu správce?** Mohl mezitím přidat vlastního. Až se dostanete zpět, projděte
výpis `docker compose exec food /food google` a hledejte v něm správce, které neznáte. Zablokujte je
v **Účtech**. Kdo koho přidal, zablokoval nebo mu změnil roli, je v logu.

S `FOOD_LOGIN=google` hesla nejsou, místo toho je [příkaz `food google`](#jen-google-bez-hesel).

Když se nové zařízení nemůže přihlásit, protože někdo pořád hádá heslo, zastavte ho na proxy
nebo ve VPN (viz [Provoz z internetu](#provoz-z-internetu)); už přihlášených zařízení se to netýká.

Nové heslo má aspoň 12 znaků a nesmí to být jméno ani běžné heslo.

## Provoz z internetu

Aplikace je napsaná tak, aby otevřená stránka přihlášení nevadila. Co z ní vidět není
nebo co sama neumí, musí udělat proxy a správce serveru:

1. **Nejdřív se přihlaste na všech zařízeních, teprve pak aplikaci otevřete ven.** Kdo zvenku
   hádá hesla, může dočasně zabránit přihlášení na *novém* zařízení. Přihlášené to neomezí a přihlášení
   na něm se prodlužuje samo.
2. **Hesla.** Nové musí mít aspoň 12 znaků a nesmí to být jméno ani běžné heslo. Dřívější kratší
   platí dál a aplikace o nich nic neřekne, takže je před otevřením změňte.
3. **Vlastní klíč ke Claude API** jen pro tuhle aplikaci, ve vlastním pracovním prostoru (workspace)
   s měsíčním limitem útraty. Když se vyčerpá, zapisovat jde dál, jen rozbory do uvolnění nebo zvýšení limitu
   nejdou. Aplikace to každému řekne a do logu napíše `the monthly spending limit of the API is used up`
   (u došlého kreditu `the account of the API has no credit left`). `FOOD_DAILY_ANALYSES` a limit u účtu hlídají jen počet rozborů. Cena
   v aplikaci je odhad, přesná částka je v Claude Console.
4. **Vlastní síť** jen pro aplikaci a proxy, bez zveřejněného portu. V síti s dalšími kontejnery by
   na aplikaci dosáhly i ony, mimo proxy a její limity. Aplikace potřebuje ven (Claude, Open Food Facts), síť tedy
   nesmí být `internal`.
5. **Filtr zemí**, když se aplikace používá jen z domova: na firewallu nebo routeru pustit na port 443
   jen adresy vlastní země. Ubere hodně náhodných pokusů, ale cílený útok nezastaví, a v zahraničí
   aplikace nepůjde. Let's Encrypt ověřuje adresu ze zahraničí, přes filtr by se tak certifikát nemusel obnovit:
   s ním nastavte v Traefiku ověření přes DNS (`dnsChallenge`). Kdo může, ať aplikaci místo otevření nechá za VPN.

Pro Traefik 3 stačí zaměnit `food.example.com` (také ve `FOOD_PUBLIC_HOST`) a jméno `letsencrypt`:

```yaml
services:
  food:
    # Místo `ports`; ostatní zůstane jako v deploy/docker-compose.example.yml.
    networks: [food-proxy]
    labels:
      - traefik.enable=true
      - traefik.docker.network=food-proxy
      # HTTP/1.1, nic jiného aplikace neumí. Nedávejte sem h2c.
      - traefik.http.services.food.loadbalancer.server.scheme=http
      - traefik.http.services.food.loadbalancer.server.port=8080

      # Přihlášení heslem i přes Google (to jsou dva požadavky): 20 naráz, pak jeden za 3 s z jedné adresy.
      - traefik.http.routers.food-login.rule=Host(`food.example.com`) && (PathPrefix(`/api/login`) || PathPrefix(`/api/setup`))
      - traefik.http.routers.food-login.entrypoints=websecure
      - traefik.http.routers.food-login.tls.certresolver=letsencrypt
      - traefik.http.routers.food-login.service=food
      - traefik.http.routers.food-login.priority=30
      - traefik.http.routers.food-login.middlewares=food-login-rate,food-inflight,food-hsts
      - traefik.http.middlewares.food-login-rate.ratelimit.average=20
      - traefik.http.middlewares.food-login-rate.ratelimit.period=1m
      - traefik.http.middlewares.food-login-rate.ratelimit.burst=20
      - traefik.http.middlewares.food-login-rate.ratelimit.sourcecriterion.ipstrategy.ipv6subnet=64

      # Data a fotky: nejvýš 20 rozdělaných požadavků z jedné adresy.
      - traefik.http.routers.food-api.rule=Host(`food.example.com`) && PathPrefix(`/api/`)
      - traefik.http.routers.food-api.entrypoints=websecure
      - traefik.http.routers.food-api.tls.certresolver=letsencrypt
      - traefik.http.routers.food-api.service=food
      - traefik.http.routers.food-api.priority=20
      - traefik.http.routers.food-api.middlewares=food-rate,food-inflight,food-hsts
      - traefik.http.middlewares.food-inflight.inflightreq.amount=20
      - traefik.http.middlewares.food-inflight.inflightreq.sourcecriterion.ipstrategy.ipv6subnet=64

      # Stránky mají asi sto souborů a nová verze je stahuje všechny; za jednou adresou může být víc telefonů.
      - traefik.http.routers.food.rule=Host(`food.example.com`) && (Method(`GET`) || Method(`HEAD`))
      - traefik.http.routers.food.entrypoints=websecure
      - traefik.http.routers.food.tls.certresolver=letsencrypt
      - traefik.http.routers.food.service=food
      - traefik.http.routers.food.priority=10
      - traefik.http.routers.food.middlewares=food-rate,food-hsts
      - traefik.http.middlewares.food-rate.ratelimit.average=50
      - traefik.http.middlewares.food-rate.ratelimit.burst=500
      - traefik.http.middlewares.food-rate.ratelimit.sourcecriterion.ipstrategy.ipv6subnet=64

      # Prohlížeč pak rok nepůjde na nešifrovanou adresu.
      - traefik.http.middlewares.food-hsts.headers.stsseconds=31536000

networks:
  food-proxy:
    external: true   # docker network create food-proxy; připojte k ní i Traefik
```

Samotný Traefik potřebuje v příkazové řádce (nebo totéž v souboru):

```
--entryPoints.web.address=:80
--entryPoints.web.http.redirections.entryPoint.to=websecure
--entryPoints.web.http.redirections.entryPoint.scheme=https
--entryPoints.websecure.address=:443
--entryPoints.websecure.transport.respondingTimeouts.readTimeout=180s
--providers.docker.exposedByDefault=false
--accessLog=true
--accessLog.format=json
--accessLog.filePath=/logs/access.log
```

Traefik svůj přístupový log sám nezkracuje a při útoku poroste rychle: přidejte `logrotate` a Traefiku po něm pošlete
signál `USR1`, aby soubor otevřel znovu.

Limity platí na adresu, kterou vidí Traefik. Ověřte v jeho logu, že jako `ClientHost` má adresy návštěvníků, a ne
adresu Dockeru nebo routeru: to by limit platil pro všechny dohromady. `forwardedHeaders.insecure` nezapínejte, adresa by se
dala podvrhnout.

**Neúspěšná přihlášení.** Aplikace o nich píše do svého logu řádek `WARN food::refusals: login failed count=3`: kolik jich
bylo od minulého řádku, nejvýš jeden řádek za 10 s, bez zadaného jména a hesla. Patří k nim i odmítnutý návrat od Googlu, špatný kód druhého kroku, nepovedené
ověření správce, špatné současné heslo při jeho změně, špatný klíč ke čtení (odpověď `401` na `/api/read/`) a špatný klíč pro Zkratky v iPhonu; ten v přístupovém logu proxy nepoznáte, protože zkratka dostává vždy odpověď `200`. **Adresu návštěvníka nezná,** vidí jen proxy, takže
se z tohohle řádku nikdo zablokovat nedá, hodí se jen k upozornění. Adresy má přístupový log Traefiku. Pro fail2ban (odpověď `422` je
špatné heslo nebo odmítnutý návrat od Googlu, `429` příliš mnoho pokusů):

```ini
[Definition]
failregex = "ClientHost":"<HOST>".*"DownstreamStatus":4(?:22|29),.*"RequestPath":"/api/(?:login|setup)(?:/[^"?]*)?["?]
datepattern = "time":"%%Y-%%m-%%dT%%H:%%M:%%S%%z
```

Na vlastním logu ji předem vyzkoušejte příkazem `fail2ban-regex`.

## Druhý krok přihlášení

Kdo chce, zapne si ho v Nastavení: po hesle se pak aplikace zeptá ještě na šestimístný
kód z Hesel v iPhonu nebo z jiné aplikace na kódy (TOTP). Hodí se hlavně tehdy, když je
aplikace dostupná z internetu. Při zapnutí ukáže osm záložních kódů, každý platí jednou.
Uložte je mimo telefon.

- **Už přihlášená zařízení** zůstanou přihlášená a na kód se neptají. Když si některým nejste
  jistí, změňte heslo, ostatní zařízení se tím odhlásí.
- **Ztracený telefon i záložní kódy:** druhý krok vypne jiný správce tím, že účtu nastaví nové
  heslo, nebo příkaz `reset-password` výše. Změna vlastního hesla ho nevypne.
- **S `FOOD_LOGIN=google`** funguje trochu jinak, viz [Co je dobré vědět](#co-je-dobré-vědět).
- **Rozdělané zapnutí** platí 15 minut a skončí i změnou hesla. Pak se začíná znovu.
- **Odemčený telefon správce** nestačí na nového správce, na nové heslo cizího účtu ani na zablokování
  správce nebo odebrání jeho role, a to ani sobě. Aplikace k tomu chce heslo toho, kdo to dělá, a kód, když
  má druhý krok zapnutý. Obyčejný účet zablokuje hned. V **Účtech** je u správců vidět, kdo ho zapnutý má.
- **Zapnul ho někdo jiný?** Odkdy je zapnutý, ukazuje Nastavení. Vypne se stejně jako při ztrátě kódů.
  Zapnutí, vypnutí i nové záložní kódy jsou v logu se jménem účtu.
- **Hodiny serveru** musí jít přesně, odchylka nad půl minuty kódy znefunkční. Aplikace to při
  přihlášení pozná a řekne, o kolik minut se liší od telefonu. Záložní kódy fungují i tak.
- **Hádání:** kdo nezná heslo, ke kódu se nedostane. Kdo ho zná, smí po pár pokusech zkoušet
  jeden kód za minutu a v každé chvíli platí tři z milionu. To je šance asi 0,4 % za den,
  poloviční po 160 dnech nepřetržitého hádání. V logu je pak u každého pokusu
  `a right password with a wrong code` s číslem účtu: změňte heslo a hádání skončí. S `FOOD_LOGIN=google`
  je to `a proof by Google with a wrong code`: někdo je v účtu přihlášený a prošel i přes Google.
- **Ukradená záloha nebo databáze** druhý krok obchází. Klíč ke kódům v ní musí být čitelný,
  jinak by je server nemohl ověřit, takže kdo z ní prolomí i heslo, spočítá si platné kódy.
  Záložní kódy a přihlášení jsou v ní jen jako otisky. Po krádeži změňte heslo a druhý krok
  vypněte a znovu zapněte, tím vznikne nový klíč.

Ostatní zařízení odhlásíte kdykoli v **Nastavení → Účet → Odhlásit ostatní zařízení**.

## Přihlášení přes Google

Místo hesla stačí vybrat svůj účet Googlu. Kdo chce, může tuhle cestu nechat jako jedinou, aplikace
pak hesla vůbec nebere. Hodí se to, když je dostupná z internetu: hádat není co a zabezpečení
přihlášení řeší Google. Dovnitř se dostane jen ten, koho v aplikaci správce nebo on sám připojil,
účet cizímu člověku sám nevznikne.

### Jak ho zapnout

Potřebujete vlastní „klienta“ u Googlu, je zdarma. Názvy v konzoli Google občas mění.

1. V [Google Cloud Console](https://console.cloud.google.com/) založte nový projekt, třeba `food`.
2. Otevřete **Google Auth Platform** a projděte úvodní nastavení: název aplikace, svůj kontaktní
   e-mail a u **Audience** volbu **External**. Žádné další oprávnění (scope) nepřidávejte,
   aplikace chce jen `openid` a `email`. Stav **Testing** nevadí, omezení testovacích účtů se na
   tyhle dva údaje nevztahují.
3. V části **Clients** zvolte **Create client**, typ **Web application**.
4. Do **Authorized redirect URIs** napište `https://` + jméno z `FOOD_PUBLIC_HOST` + `/google`,
   tedy třeba `https://food.example.com/google`. Máte-li adres víc, přidejte každou, i s portem.
   Musí sedět na znak. **Authorized JavaScript origins** nechte prázdné. Přesné adresy vypíše
   aplikace po zapnutí do logu na řádek `login by Google; its redirect addresses`.
5. Zkopírujte **Client ID** a **Client secret** hned, tajemství konzole později celé neukáže. Dejte
   je do `.env` vedle `docker-compose.yml` jako `FOOD_GOOGLE_CLIENT_ID` a `FOOD_GOOGLE_CLIENT_SECRET`,
   do gitu nepatří. V `docker-compose.yml` je aplikaci předejte, jako je to v příkladu.
6. Restartujte aplikaci. Na přihlášení přibude tlačítko **Přihlásit se přes Google**.
7. Přihlaste se ještě heslem a v **Nastavení → Přihlášení přes Google** si účet připojte. Ostatním
   ho připíše správce v **Účty → Google**, nebo si ho připojí sami.

Google vrací prohlížeč jen na jméno s HTTPS, na holou IP adresu ne. Bez `FOOD_PUBLIC_HOST` se tlačítko
neukáže a v logu je proč. Dostupná z internetu být aplikace nemusí, adresu musí otevřít jen
prohlížeč. Server sám se ale musí dostat na `oauth2.googleapis.com`.

### Jen Google, bez hesel

1. Připojte Google aspoň jednomu správci a vyzkoušejte, že se jím přihlásí.
2. Projděte, co vypíše `docker compose exec food /food google`. Google, který si k účtu kdysi připojil
   někdo, kdo znal heslo, účet otevře i po přepnutí. Adresu, kterou neznáte, odeberte v **Účty → Google**,
   svou v Nastavení, a dejte účtu nové heslo.
3. Nastavte `FOOD_LOGIN=google` a restartujte.
4. Každý správce ať si v Nastavení zapne druhý krok, chrání pak správu účtů na odemčeném telefonu
   (viz níže). Zapnout ho jde kdykoli.

Přihlášení heslem, změnu i nové heslo server od té chvíle odmítá. Kdo se dřív přihlásil
heslem, je odhlášený a přihlásí se znovu přes Google; co v telefonu čeká na odeslání, tam zůstane. Klíče
pro Zkratky v iPhonu a ke čtení platí dál, ať si každý v Nastavení zruší ty, které nezná. Hesla v databázi zůstanou
uložená (jako otisky) a po odebrání `FOOD_LOGIN` zase platí.

**Návrat k heslům:** účet, který vznikl až s `FOOD_LOGIN=google`, žádné heslo nemá. Přes Google se přihlásí
dál, ale nemá čím potvrdit nic, co chce heslo, ani si vlastní nastavit. Dá mu ho až příkaz
[`food reset-password`](#první-spuštění), který zároveň odpojí Google. Ten si pak účet připojí znovu v Nastavení.

- **Kdo se může přihlásit**, vypíše `docker compose exec food /food google`.
- **Nikdo se nemůže přihlásit?** Aplikace to řekne na přihlašovací stránce i v logu
  (`NO ADMINISTRATOR HAS LOGGED IN BY GOOGLE YET`). Účtu připíšete e-mail tímhle příkazem, funguje vždy, i když
  správce o svůj Google přišel. Účet všude odhlásí, zruší mu klíče pro Zkratky i ke čtení a vypne druhý krok:

  ```sh
  docker compose exec food /food google JMÉNO E-MAIL
  ```

  Hesla příkaz nemění. Kde se přihlašuje i heslem, stačí pak to dosavadní samo, bez kódu. Může-li ho znát
  někdo jiný, spusťte nejdřív `food reset-password` a pak tenhle příkaz. Zablokovaný účet
  oba příkazy odblokují a s `--admin` na konci mu vrátí i správu účtů. Potom projděte výpis `food google`,
  jestli v něm není správce, kterého neznáte. Když ten e-mail už má jiný účet, příkaz řekne který a nic nezmění:
  nejdřív stejným příkazem připište jiný e-mail tomu účtu.

- **Prázdná databáze:** první správce napíše jednorázový kód z logu a jméno a pokračuje ke Googlu.
- **Poslednímu správci**, který se už přes Google přihlásil, aplikace Google odebrat nedovolí,
  ani ho zablokovat. Jen pozvaný se nepočítá, v jeho adrese může být překlep.

### Co je dobré vědět

- **Připsaný e-mail je pozvánka.** Platí pro první přihlášení, pak je účet svázaný s konkrétním účtem
  Googlu, ať se e-mail změní jakkoli. Do té doby se dostane dovnitř každý, kdo má u Googlu tenhle
  e-mail ověřený, proto nepoužitá pozvánka po 14 dnech končí. Překlep může pustit cizího člověka.
  Google ručí jen za adresy `@gmail.com` a firemní Google Workspace, u jiné se může přihlásit i ten, kdo ji
  měl dřív. Zvěte proto ty první, nebo ať si každý účet připojí sám v Nastavení.
- **Kdo někdy znal heslo**, mohl si k účtu připojit svůj Google a nové heslo ho samo neodpojí. Proto je
  připojený účet i s datem vidět v Nastavení a při změně hesla jde rovnou odpojit (kdo má druhý krok, zadá i kód). Nové heslo od
  správce nebo z příkazu `reset-password` Google odpojí vždy. Každé připojení i odpojení je v logu.
- **Druhý krok aplikace** se po přihlášení přes Google neptá, i když ho máte zapnutý. Zapněte si
  dvoufázové ověření u Googlu. Kdo se dostane do vašeho Googlu, dostane se i do jídelníčku.
- **Odemčený telefon.** Nového správce, e-mail k účtu a podobné věci musí správce potvrdit znovu:
  heslem (a kódem, má-li druhý krok), v režimu jen s Googlem novou cestou přes Google. Ta druhá má
  ale mez: Google na přání aplikace o heslo znovu nežádá, takže v telefonu, kde je správce ke Googlu
  přihlášený, stačí účet vybrat. Kdo drží jeho odemčený telefon, tuhle pojistku nejspíš projde.
  Proto ať si každý správce zapne druhý krok, pak zadá i kód.
- **Druhý krok bez hesel.** Zapne se po potvrzení přes Google prvním kódem z aplikace. Vypnutí a nové
  záložní kódy chtějí potvrzení i kód, nebo záložní kód. Ptá se na něj jen správa účtů, přihlášení přes Google
  ne, takže kdo účty nespravuje, nic tím nezíská. Kód mějte v aplikaci, která se sama zamyká, třeba v Heslech
  v iPhonu. Dokud správce druhý krok nemá, může mu ho na odemčeném telefonu zapnout i ten, kdo ho drží. Kdo
  přijde o telefon i záložní kódy, tomu ho vypne jiný správce tím, že účtu v **Účtech** znovu napíše e-mail, nebo
  příkaz `food google JMÉNO E-MAIL`; obojí účet všude odhlásí. Nikdo se tím nezamkne, na kód se přihlášení neptá.
- **iPhone, ikona na ploše:** cesta ke Googlu a zpět má zůstat v aplikaci na ploše, na skutečném
  telefonu to ale ještě nikdo nevyzkoušel. Kdyby se Google otevřel v Safari, přihlášení skončí větou, že začalo
  v jiném prohlížeči. Než zapnete `FOOD_LOGIN=google`, zkuste to z ikony na svém telefonu.
- **Omezení na proxy.** Aplikace dokončí nejvýš 60 přihlášení přes Google za minutu z neznámých
  zařízení, dohromady od všech. Kdo by ten počet schválně vyčerpával, zdrží přihlášení nového telefonu
  (zařízení, která se už někdy přihlásila, ne). U aplikace dostupné z internetu proto na proxy omezte
  počet požadavků z jedné adresy na všechno, co začíná `/api/login` nebo `/api/setup`, tedy i na cesty Googlu.
  Příklad v části [Provoz z internetu](#provoz-z-internetu) to tak má.
- **Když Google neodpovídá**, přihlásit se přes něj nejde. Přihlášených zařízení se to netýká,
  ta Google nepotřebují.
- **Co Google ví:** že a kdy jste se do aplikace přihlásili a její adresu. O jídle nic. Aplikace si od něj uloží
  číslo účtu a e-mail, jeho tokeny ne.
- **Log proxy:** v adrese návratu `/google?code=…` je jednorázový kód. Bez cookie vašeho prohlížeče
  a tajemství klienta je k ničemu, přesto log přístupů nikomu nedávejte.
- **Uniklé tajemství klienta** v konzoli zrušte a vytvořte nové. Samo účet neotevře, pomohlo by ale tomu,
  kdo by vydával svou stránku za vaši.

## Stažení deníku do počítače

Každý si v Nastavení, Přístup ke čtení, může udělat klíč, se kterým program na jeho počítači přečte jeho jídla a fotky,
aby bylo vidět, kde se rozbor plete. Klíč nic nezapíše, k váze, potížím ani jiným účtům se nedostane a nejpozději za 90 dní
skončí. Stačí Python, nic se neinstaluje:

```sh
read -rs FOOD_READING_KEY && export FOOD_READING_KEY   # vložte klíč, na obrazovce ani v historii nebude
python3 tools/download-diary.py https://food.example.com ~/food-diary
```

Přerušené stahování naváže, když příkaz spustíte znovu. **Ve složce jsou osobní údaje:** patří mimo jakýkoli
repozitář i sdílené složky, a až nebude potřeba, smažte ji a klíč zrušte.

## Nastavení

Vše se nastavuje proměnnými prostředí.

| Proměnná | Výchozí | Význam |
|---|---|---|
| `FOOD_ANTHROPIC_API_KEY` | (prázdné) | Klíč ke Claude API. Bez něj funguje vše kromě rozboru. |
| `FOOD_PUBLIC_HOST` | (prázdné) | Jméno, pod kterým je aplikace dostupná, např. `food.example.com`. Bez `https://` a cesty; jiný port než 443 sem patří také, např. `food.example.com:8443`. Víc adres se odděluje čárkou, např. `food.example.com,food.example.com:8444` pro domácí síť a pro VPN na jiném portu. Jiné jméno odmítne a cookie posílá jen přes HTTPS. |
| `FOOD_GOOGLE_CLIENT_ID` | (prázdné) | Klient pro [přihlášení přes Google](#přihlášení-přes-google). Jen spolu s tajemstvím, jinak aplikace nenaběhne. |
| `FOOD_GOOGLE_CLIENT_SECRET` | (prázdné) | Tajemství toho klienta. |
| `FOOD_LOGIN` | `password` | `google`: jen přes Google, bez hesel. |
| `FOOD_GOOGLE_URL` | (prázdné) | Náhradní Google na `http://127.0.0.1:…`, jen pro testy a vývoj. |
| `FOOD_DAILY_ANALYSES` | `30` | Nejvíc rozborů na uživatele a den, dokud mu správce v Účtech nenastaví jiný. |
| `FOOD_MODEL` | `claude-haiku-5-5` | Model pro běžný rozbor, pokud účet nemá v Účtech vlastní volbu. |
| `FOOD_MODEL_PRECISE` | `claude-sonnet-5-6` | Model pro „Zkusit přesněji“ u účtů s volbou „Levný“. |
| `FOOD_TIMEZONE` | `Europe/Prague` | Časové pásmo, podle kterého se určuje den a čas. |
| `FOOD_LISTEN` | `0.0.0.0:8080` | Adresa a port serveru. |
| `FOOD_DB` | `/data/food.sqlite` | Soubor s databází. |
| `FOOD_ANTHROPIC_BASE_URL` | (prázdné) | Jiná adresa API, pro testy a vývoj. |
| `FOOD_OPEN_FOOD_FACTS` | `on` | `off` vypne hledání čárových kódů i výrobků podle názvu v Open Food Facts. Vlastní potraviny a dřív nalezené výrobky se najdou dál. |
| `FOOD_OPEN_FOOD_FACTS_URL` | (prázdné) | Jiná adresa Open Food Facts, pro testy a vývoj. |

K rozboru se posílá jen fotka bez metadat, poznámka nebo text receptu, případně délka ruky a to,
zda se hodnotí dieta. Jméno, profil ani historie ne. Při opravě jednou větou jde
místo fotky a poznámky ta věta a současný obsah opravovaného jídla. Potíže po
jídle se neposílají nikdy.

Neznámý čárový kód hledá server v databázi [Open Food Facts](https://openfoodfacts.org).
Pošle jen číslice kódu a jméno s verzí aplikace, nic o člověku ani o deníku, a nic
tam nenahrává. Ptá se nejvýš desetkrát za minutu (jeden člověk šestkrát) a jen po načtení kódu, nalezený
výrobek si pamatuje a obnoví ho nejdřív za 30 dní, při podezřelém poklesu tuku už za den. Kódy, které tiskne obchod na
vážené zboží, nehledá. Data tvoří dobrovolníci a bývají neúplná nebo chybná, zjevné
nesmysly aplikace označí a chybějící hodnotu nebere jako nulu.

Výrobky podle názvu hledá server ve vyhledávači Open Food Facts
([search.openfoodfacts.org](https://search.openfoodfacts.org/docs)), jen po klepnutí na Hledat výrobky,
nikdy při psaní. Pošle napsaná slova (nejvýš šest) a jméno s verzí aplikace, nic jiného. Hledá nejvýš osmkrát
za minutu (jeden člověk pětkrát), stejnou odpověď si den pamatuje, jen v paměti a bez toho, kdo se ptal.
Slova se nezapisují do databáze ani do logu. Hodnoty v seznamu jsou jen pro výběr, zapisují se ty, které přijdou
s kódem vybraného výrobku.

## Vydání

Verze v `Cargo.toml` se zvýší, commit se pošle do `main` a po zelené CI dostane tag
`vX.Y.Z`. Workflow odmítne tag, který nesedí s verzí, není na `main` nebo jeho commit
nemá zelenou CI. Pro obě platformy pak image postaví, vyzkouší a teprve potom vydá.

Totéž doma (s Podmanem místo Dockeru přidejte `--format docker`):

```sh
docker build -t food:smoke .
python3 tools/image-smoke.py food:smoke
```

## Vývoj

Potřebujete Rust (verzi určuje `rust-toolchain.toml`). Bez klíče k API poslouží
falešný server, který vrací vymyšlená jídla:

```sh
mkdir -p dev-data
python3 tools/fake-claude.py &
python3 tools/fake-products.py &     # vymyšlené výrobky, kódy jsou v něm nahoře
FOOD_DB=dev-data/food.sqlite FOOD_LISTEN=127.0.0.1:8188 \
  FOOD_OPEN_FOOD_FACTS_URL=http://127.0.0.1:8191 \
  FOOD_ANTHROPIC_API_KEY=vyvoj FOOD_ANTHROPIC_BASE_URL=http://127.0.0.1:8189 cargo run
```

Frontend v `web/` je součástí binárky, po jeho změně je potřeba nový build. Je bez
frameworku i bez kroku sestavení. Soubory si telefon ukládá (`web/sw.js`), takže
nová verze se ukáže až při druhém otevření stránky.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
node tests/web/run.mjs --changed main   # testy v prohlížečích, viz tests/web/README.md
python3 tools/dep-age.py            # nic mladšího než 5 dní
python3 tools/licenses.py --check   # bez --check soubor přegeneruje
```

Texty nápovědy jsou ve `web/js/help/`. Název tlačítka se v nich píše mezi hvězdičky
a test `help-names` hlídá, že na některé obrazovce opravdu je. Kolik má stát
jeden rozbor, ví jen server: ceník je v `src/price.rs`, čekaný počet tokenů v `src/models.rs`. Odtud to mají Účty i tabulka
útraty v nápovědě. Krátké video se v nápovědě ukáže,
když je při sestavení ve složce `web/video/` jako `help.mp4` s obrázkem `help.jpg`
a titulky `help.vtt`, ze kterých se pod videem ukážou jeho slova.
Je součástí binárky a vidí ho i nepřihlášený, takže v něm nesmí být nic soukromého. Video a obrázek patří i do `tools/allowed-images.txt`.
Binárku i obraz zvětší o svou velikost, teď o 2,9 MB. V paměti serveru místo nezabírá: posílá se po kouskách rovnou
z binárky, i když ho pouští víc lidí naráz. V telefonu zůstane jen obrázek a titulky, dohromady 0,1 MB.

Pokyn pro rozbor jídla hlídá test: každá jeho změna mění odhady, takže se musí nejdřív
porovnat s vydaným pokynem (`src/claude/released`) na stejných fotkách (`*.jpg` tak, jak
je posílá aplikace, poznámka k `obed.jpg` může být v `obed.txt`). Porovnání se ptá
skutečného modelu, u každé fotky třikrát, takže to něco stojí: vydaným pokynem dvakrát,
aby bylo vidět, jak se odpovědi liší samy od sebe. Vezme nejvýš 25 fotek, vypíše počet
tokenů a řekne, jestli nový pokyn splnil všechny čtyři podmínky. Klíč a modely bere
z prostředí jako server:

```sh
FOOD_COMPARE_PHOTOS=slozka cargo test --locked --lib comparison::comparison -- --ignored --nocapture
cargo test --locked --lib comparison::release -- --ignored   # až když je splnil: uloží ho jako vydaný
```

Do repozitáře nepatří databáze ani cizí fotky. Obrázek projde kontrolou v CI, jen
když je v [tools/allowed-images.txt](tools/allowed-images.txt) i s původem a licencí.

Vše, co k vývoji patří, ale nesmí být veřejné (poznámky, ukázková data, klíče, další
pracovní kopie), má místo ve složce `local/`. Git i sestavení image ji vynechávají:

- Nespouštějte `git clean -x` ani `-X`: smaže i ignorované soubory, tedy celý obsah `local/`.
- Nepřidávejte z ní nic přes `git add -f`, repozitář je veřejný.
- Další pracovní kopie: `git worktree add local/worktrees/nazev vetev`. Každá má vlastní
  `target/` o několika GB, po dokončení práce se dá bez obav smazat.
- `tools/download-diary.py` do repozitáře schválně nezapisuje, ani do `local/`. Deník
  stahujte do složky mimo něj.

## Licence

[MIT](LICENSE). Licence knihoven jsou v [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

Hodnoty výrobků nalezených podle čárového kódu nebo názvu jsou z databáze
[Open Food Facts](https://openfoodfacts.org) pod licencí
[ODbL 1.0](https://opendatacommons.org/licenses/odbl/1-0/). Aplikace je drží odděleně
od vlastních potravin a zdroj uvádí u jídla i v exportu. Součástí repozitáře ani image
nejsou.

Hodnoty základních potravin jsou z [USDA FoodData Central](https://fdc.nal.usda.gov/),
volné dílo pod [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).
Podrobnosti: [docs/zakladni-potraviny.md](docs/zakladni-potraviny.md).
