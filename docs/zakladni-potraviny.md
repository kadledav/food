# Základní potraviny

Seznam běžných potravin s hodnotami na 100 g, který je součástí aplikace. Najde se
při hledání v „Přidat položku“ (zápis ručně, úprava jídla, recept) a ve „Znovu“,
i bez signálu.

## Odkud hodnoty jsou

Z [USDA FoodData Central](https://fdc.nal.usda.gov/): vydání SR Legacy (duben 2018) a
Foundation Foods (29. 10. 2026). Data jsou volné dílo pod
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/), uvedení zdroje je jen
prosba. Prohlášení je na <https://fdc.nal.usda.gov/api-guide/> v části „Licensing“,
přečteno 24. 12. 2026. Doporučená citace: U.S. Department of Agriculture, Agricultural
Research Service. FoodData Central, 2019. fdc.nal.usda.gov.

Žádná hodnota není napsaná rukou. Rukou jsou jen dvě tabulky v `tools/basic-foods/`:

| Soubor | Co v něm je |
| --- | --- |
| `foods.txt` | český název, další názvy, číslo řádku v USDA (FDC id), obvyklá porce, příznaky, případně proč kontrola energie neplatí |
| `recipes.txt` | potraviny a jídla, které USDA nemá: z kterých řádků a kolik gramů se počítají a kolik to celé váží hotové |
| `list.tsv` | výsledek se vším: hodnoty, i nasycené tuky, řádek USDA, zdroj a licence u každé potraviny |

Skript z nich a ze souborů USDA udělá `list.tsv` a `web/js/basic-foods-list.js`. Ten je
v aplikaci a rukou se nemění.

## Co je dobré vědět

- **Sacharidy jsou bez vlákniny**, jako na zdejších obalech. USDA je uvádí i s ní, skript ji odečítá.
- **Energie** je z USDA. Když nesedí na 15 % s výpočtem (bílkoviny a sacharidy 4, tuky 9, vláknina 2, alkohol 7 kcal na gram) a rozdíl je přes 5 kcal, musí mít řádek důvod: alkohol, kyselina, koření, energie vlákniny.
- **Odhad**: jídla z `recipes.txt` (guláš, knedlík, český chléb, polotučný tvaroh) jsou jen spočítaná a aplikace to u nich píše. Každý vaří jinak, proto má tuk i horní odhad o čtvrtinu vyšší; pouhé směsi (mléko 1,5 %) ho nemají.
- **Co se u nás liší, je vynechané**: tlačenka, jitrnice, tavený sýr, eidam 30 %, žervé, uzený losos, nealkoholické pivo, ovesný nápoj. Lepší je hodnota z obalu.
- Uzeniny a pečivo jsou americké výrobky nejbližší těm našim. U konkrétního výrobku je přesnější čárový kód.
- Do jídla se hodnoty zapíšou jako u jiných položek. Změna seznamu proto nic zapsaného nezmění. Databáze zdroj neukládá: stránka ho pozná podle názvu a hodnot, a když je člověk přepíše, zdroj u nich nestojí.

## Jak seznam sestavit znovu

Stáhnout do prázdné složky mimo repozitář (klíč ani účet není potřeba):

- <https://fdc.nal.usda.gov/fdc-datasets/FoodData_Central_sr_legacy_food_csv_2018-04.zip>
- <https://fdc.nal.usda.gov/fdc-datasets/FoodData_Central_foundation_food_csv_2026-10-29.zip>

```sh
python3 -I tools/basic-foods/build.py SR_LEGACY.zip FOUNDATION.zip
cargo test --test basic_foods
cargo build && node tests/web/run.mjs --only basic-foods
```

Skript bere jen tahle vydání (kontroluje SHA-256). Na novější se přechází, až když je
venku aspoň pět dní: v `build.py` se změní otisk a název, tady odkaz a datum.

Nová potravina je řádek ve `foods.txt`. Číslo řádku se najde na
<https://fdc.nal.usda.gov/food-search>; pozor na syrové a vařené, s kůží a bez, s nálevem a
bez něj. Běžnější potravina patří ve skupině výš, hledání to pořadí drží.
