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
| `plain-words.txt` | obyčejná slova, která nesmějí vést k nejlibovější potravině svého druhu |
| `list.tsv` | výsledek se vším: hodnoty, řádek USDA, zdroj a licence u každé potraviny |

Skript z nich a ze souborů USDA udělá `list.tsv` a `web/js/basic-foods-list.js`. Ten je
v aplikaci a rukou se nemění.

## Co je dobré vědět

- **Sacharidy jsou bez vlákniny**, jako na zdejších obalech. USDA je uvádí i s ní, skript ji odečítá.
- **Energie** je z USDA. Když nesedí na 15 % s výpočtem (bílkoviny a sacharidy 4, tuky 9, vláknina 2, alkohol 7 kcal na gram) a rozdíl je přes 5 kcal, musí mít řádek důvod: alkohol, kyselina, koření, energie vlákniny.
- **Nasycené tuky, cukry a sůl** jsou jen na ukázku, do ničeho se nepočítají. Cukry jsou USDA celkové cukry, sůl je sodík × 2,5, jak to počítají obaly. Kde je USDA nemá, je prázdné políčko a aplikace řekne „neví se“; nikdy ne nula. Stejně tak nasycené tuky u řádku, který má tuk a všechny nenasycené rovné nule (lískooříškový krém): takový tuk není. Sůl jídel z `recipes.txt` se neví, protože recepty solení neuvádějí, a ze stejného důvodu ani sůl vařených obilovin, těstovin, zeleniny a luštěnin (rýže, brambory, čočka): USDA je vaří bez soli, doma se solí. Syrové a suché svou hodnotu mají.
- **Odhad**: jídla z `recipes.txt` (guláš, knedlík, český chléb, polotučný tvaroh) jsou jen spočítaná a aplikace to u nich píše. Každý vaří jinak, proto má tuk i horní odhad o čtvrtinu vyšší; pouhé směsi (mléko 1,5 %) ho nemají.
- **Příznaky** (smažené, tučné maso, smetana…) jsou jisté jen tam, kde je napsal člověk do tabulek. `-` znamená „podíval se, nic z toho v tom není“ (jablko, rýže, vařené brambory). Prázdné znamená, že záleží na úpravě nebo na člověku (sázené vejce, guláš, česnek, losos): aplikace se pak zeptá. Jídlo ze samých jistých potravin se na nic neptá, jedna nejistá stačí, aby se nevědělo. Kdo potravinu přejmenuje nebo jí přepíše hodnoty, o té už se neví nic.
- **Obyčejné slovo nevede k nejlibovější potravině.** Kdo napíše „tvaroh“, „mleté maso“, „uzené“ nebo „ryba“, nesmí dostat tu s nejmenším tukem, jinak by o tuku navíc nevěděl. Když není jisté, co se u nás pod slovem myslí, vede k té obvyklé tučnější, nebo k žádné. Libová má v názvu „libové“, „light“ nebo „bez kůže“. Slova hlídá `plain-words.txt`: skript skončí chybou, když slovo vede jinam nebo k potravině, která nemá víc tuku než libovější vedle ní. U druhů, které se tukem liší o desetiny gramu (šunka, zelenina, treska), se nehlídá nic.
- **Co se u nás liší, je vynechané**: tlačenka, jitrnice, tavený sýr, eidam 30 %, žervé, pomazánkové máslo, brynza, tvarůžky, uzený losos, kuřecí paštika, treska v majonéze, zavináč, škvarky (USDA má jen vepřové kůže), langoš, nealkoholické a silné pivo, ovesný nápoj, sladkokyselé okurky. Lepší je hodnota z obalu.
- **Kusy**: u potravin, jejichž obvyklá porce je jeden celý kus (rohlík, vejce, jablko, banán…), jde místo gramů napsat počet kusů, i půlky. Uloží se gramy. Seznam je `PIECES` ve `web/js/basic-foods.js` a váha kusu je obvyklá porce z `foods.txt`. Patří tam jen to, u čeho je váha kusu odkud ověřit: porce stejného řádku v USDA (rohlík 43 g podle toho, jak se u nás prodává). Mléko, rýže, maso, krajíc chleba ani jahody tam nejsou.
- Nejbližší, ne stejné: špekáček je klobáska knackwurst, koleno je pečená přední noha s tukem. Uzená makrela je odhad ze syrové, která uzením ztratí vodu.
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

Když se mění jen příznaky, soubory USDA nejsou potřeba:

```sh
python3 -I tools/basic-foods/build.py --flags
```

Skript bere jen tahle vydání (kontroluje SHA-256). Na novější se přechází, až když je
venku aspoň pět dní: v `build.py` se změní otisk a název, tady odkaz a datum.

Nová potravina je řádek ve `foods.txt`. Číslo řádku se najde na
<https://fdc.nal.usda.gov/food-search>; pozor na syrové a vařené, s kůží a bez, s nálevem a
bez něj. Běžnější potravina patří ve skupině výš, hledání to pořadí drží.
