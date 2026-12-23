# food

*A small self-hosted food diary for a few people: take a photo of a meal, Claude
estimates its nutrition, you confirm or correct it. One Rust binary with SQLite, a
mobile web UI in Czech. MIT licensed.*

Jídelníček pro několik lidí, který běží na vlastním serveru. Ve vývoji.

- Jídlo se vyfotí nebo popíše jednou větou, hodnoty odhadne Claude.
- „Můžu tohle?“ posoudí jídlo nebo celý jídelní lístek dřív, než si člověk dá.
- Volitelně hlídá tuk při šetřící dietě. Je to orientační pomůcka, ne rada lékaře.
- Každý vidí jen svoje záznamy, ani správce nevidí cizí.

Zadání je v [docs/requirements.md](docs/requirements.md), popis API v
[docs/api.md](docs/api.md).

## Stránky

Jsou to webové stránky pro telefon (navržené pro iPhone 16 Pro a 18 Pro),
fungují i na počítači. Na iPhonu je jde ze Safari přidat na plochu: Sdílet,
Přidat na plochu. Pak se otevírají na celou obrazovku.

- **Den:** nahoře kolik tuku dnes zbývá, pod tím energie, posledních 28 dní
  a jídla od nejnovějšího. Bez diety je nahoře energie.
- **Zápis:** Vyfotit, případně poznámka, Zapsat. Jde i fotka z galerie nebo jen
  text. Fotka se zmenší už v telefonu.
- **Bez signálu:** aplikace se otevře a jídlo se zapíše. Zůstane v telefonu,
  dokud ho server nepotvrdí, a odešle se samo, jakmile to jde a aplikace je
  otevřená. Dvakrát se nezapíše.
- **Jídlo:** z čeho se skládá, co udělalo s dneškem, porce ½, 1, 1½ nebo 2,
  doplňující otázka, důkladnější rozbor, změna času a smazání.
- **Nastavení:** dieta s limity, délka ruky, heslo, odhlášení.

Otevírání bez signálu potřebuje HTTPS (nebo `localhost`), jinak to prohlížeč
nedovolí.

## První spuštění

Dokud neexistuje žádný účet, aplikace při startu vypíše do logu jednorázový kód.
S ním se v prohlížeči založí první správce, ten pak zakládá ostatní.

Když správce zapomene heslo, vypíše mu nové příkaz `food reset-password JMÉNO`
(v kontejneru aplikace).

## Nastavení

Vše se nastavuje proměnnými prostředí.

| Proměnná | Výchozí | Význam |
|---|---|---|
| `FOOD_ANTHROPIC_API_KEY` | (prázdné) | Klíč ke Claude API. Bez něj funguje vše kromě rozboru. |
| `FOOD_PUBLIC_HOST` | (prázdné) | Jméno, pod kterým je aplikace dostupná, např. `food.example.com`. Jiné jméno odmítne a cookie posílá jen přes HTTPS. |
| `FOOD_DAILY_ANALYSES` | `30` | Nejvíc rozborů na uživatele a den. |
| `FOOD_MODEL` | `claude-haiku-5-5` | Model pro běžný rozbor. |
| `FOOD_MODEL_PRECISE` | `claude-sonnet-5-6` | Model pro „Zkusit přesněji“. |
| `FOOD_TIMEZONE` | `Europe/Prague` | Časové pásmo, podle kterého se určuje den a čas. |
| `FOOD_LISTEN` | `0.0.0.0:8080` | Adresa a port serveru. |
| `FOOD_DB` | `/data/food.sqlite` | Soubor s databází. |
| `FOOD_ANTHROPIC_BASE_URL` | (prázdné) | Jiná adresa API, pro testy a vývoj. |

K rozboru se posílá jen fotka bez metadat, poznámka, případně délka ruky a to,
zda se hodnotí dieta. Jméno, profil ani historie ne.

## Vývoj

Potřebujete Rust (verzi určuje `rust-toolchain.toml`). Bez klíče k API poslouží
falešný server, který vrací vymyšlená jídla:

```sh
mkdir -p dev-data
python3 tools/fake-claude.py &
FOOD_DB=dev-data/food.sqlite FOOD_LISTEN=127.0.0.1:8188 \
  FOOD_ANTHROPIC_API_KEY=vyvoj FOOD_ANTHROPIC_BASE_URL=http://127.0.0.1:8189 cargo run
```

Frontend v `web/` je součástí binárky, po jeho změně je potřeba nový build. Je bez
frameworku i bez kroku sestavení. Soubory si telefon ukládá (`web/sw.js`), takže
nová verze se ukáže až při druhém otevření stránky.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
python3 tools/dep-age.py            # nic mladšího než 5 dní
python3 tools/licenses.py --check   # bez --check soubor přegeneruje
```

Do repozitáře nepatří databáze ani cizí fotky. Obrázek projde kontrolou v CI, jen
když je v [tools/allowed-images.txt](tools/allowed-images.txt) i s původem a licencí.

## Licence

[MIT](LICENSE). Licence knihoven jsou v [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).
