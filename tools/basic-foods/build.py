#!/usr/bin/env python3
"""Makes the list of basic foods from USDA FoodData Central.

    python3 -I tools/basic-foods/build.py SR_LEGACY.zip FOUNDATION.zip
    python3 -I tools/basic-foods/build.py --flags

The second one needs no files of USDA: it only puts the flags of the tables
into the list that is there.

`foods.txt` says which row a food is, `recipes.txt` what is counted from more
rows, `plain-words.txt` which words may not lead to the leanest food of its
kind. No value is written by hand. The result are `list.tsv` with everything
about each food, for people and tests, and the short list of the pages. Which
files to download and from where: docs/zakladni-potraviny.md.
"""

import csv
import hashlib
import io
import json
import re
import sys
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIST = HERE / "list.tsv"
PAGES = HERE.parents[1] / "web" / "js" / "basic-foods-list.js"

# Exactly these releases, so that the same list comes out every time.
SOURCES = [
    ("sr_legacy_food", "SR Legacy 2018-04", "b80817294b8850530aaedf2e515c02593b1824f763a0ff356e5c2081643e6fd0"),
    ("foundation_food", "Foundation Foods 2026-10", "c3158a5d1b758f56ef20ec76d93603d2bf872e739d51f5f3079e3ef46181351a"),
]

# Numbers of nutrients at USDA; where there are more, the first one that a row has.
ENERGY = ("1008", "2048", "2047")
FIBER = ("1079", "2033")
SUGARS = ("2000", "1063")
PROTEIN, FAT, CARBS, ALCOHOL, SATURATED, SODIUM = "1003", "1004", "1005", "1018", "1258", "1093"
# Monounsaturated and polyunsaturated fat.
UNSATURATED = ("1292", "1293")
# Breakfast cereals, vegetables, legumes, grains and pasta: people cook them in
# salted water, USDA without salt, whether its description says so or not.
COOKED_WITH_SALT = {"8", "11", "16", "20"}
COOKED = re.compile(r"\b(cooked|boiled|baked|sauteed|stir-fried|frozen, prepared)\b", re.IGNORECASE)
WITH_SALT = re.compile(r"\b(with salt|salt added in)\b", re.IGNORECASE)
# Of a milligram of sodium, as labels here count it.
GRAMS_OF_SALT = 2.5 / 1000
# Dairy and eggs, fats, poultry, sausages, pork, beef, fish, lamb and game:
# there a row without fiber has none.
WITHOUT_FIBER = {"1", "4", "5", "7", "10", "13", "15", "17"}

FLAGS = {"f": "fried", "m": "fatty_meat", "c": "cream", "a": "alcohol", "s": "spicy", "b": "bloating"}
# In the tables and on the pages: somebody has looked and none of them applies.
# An empty column says that it depends, so the person is asked.
NONE_MARK, NONE = "-", "none"
NUMBERS = ("kcal", "protein", "carbs", "fat", "fat_high", "saturated", "sugars", "salt", "fiber")
# The app says that they are unknown, so a row may do without.
DETAILS = ("saturated", "sugars", "salt")
COLUMNS = ("name", "others", "grams", *NUMBERS, "flags", "kind", "rows", "weight", "usda", "source", "reason")

ROUNDING = 1.0
# How much a part may be over its whole, as on labels.
ROUNDING_PART = 0.5
# Of the numbers in the list, one for the others.
DIGITS = {"kcal": None, "salt": 2}
ENERGY_SHARE, ENERGY_LEAST = 0.15, 5.0


class Wrong(Exception):
    """Something in the tables or in the data that has to be put right."""


def usda(paths):
    """{id: {description, category, nutrients}} of both files."""
    rows = {}
    for path, (kind, release, wanted) in zip(paths, SOURCES, strict=True):
        content = Path(path).read_bytes()
        if hashlib.sha256(content).hexdigest() != wanted:
            raise Wrong(f"{path} is not the release that the list is made from")
        with zipfile.ZipFile(io.BytesIO(content)) as archive:
            names = {name.rsplit("/", 1)[-1]: name for name in archive.namelist()}

            def table(name):
                return csv.DictReader(io.TextIOWrapper(archive.open(names[name]), "utf-8-sig"))

            found = {
                row["fdc_id"]: {"description": row["description"], "category": row["food_category_id"], "release": release, "nutrients": {}}
                for row in table("food.csv")
                if row["data_type"] == kind
            }
            for row in table("food_nutrient.csv"):
                if row["fdc_id"] in found and row["amount"]:
                    found[row["fdc_id"]]["nutrients"][row["nutrient_id"]] = float(row["amount"])
        rows.update(found)
    return rows


def lines(name, columns):
    """The rows of a table made by hand, as lists of texts."""
    for number, line in enumerate((HERE / name).read_text("utf-8").splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        parts = [part.strip() for part in line.split("|")]
        if len(parts) != columns:
            raise Wrong(f"{name}:{number}: {len(parts)} columns instead of {columns}")
        yield parts


def values_of(rows, number, reason=""):
    """What 100 g of one row of USDA have, carbohydrates without fiber as on labels here."""
    if number not in rows:
        raise Wrong(f"no row {number} at USDA")
    row = rows[number]
    has = row["nutrients"]

    def one(*names):
        return next((has[name] for name in names if name in has), None)

    fiber = one(*FIBER)
    if fiber is None and (row["category"] in WITHOUT_FIBER or reason == "alkohol"):
        fiber = 0.0
    values = {
        "kcal": one(*ENERGY), "protein": one(PROTEIN), "carbs": one(CARBS), "fat": one(FAT),
        "saturated": one(SATURATED), "sugars": one(*SUGARS), "salt": one(SODIUM), "fiber": fiber, "alcohol": one(ALCOHOL) or 0.0,
    }
    missing = [name for name, value in values.items() if value is None and name not in DETAILS]
    if missing:
        raise Wrong(f"{number} {row['description']}: no {', '.join(missing)}")
    values["carbs"] = max(values["carbs"] - fiber, 0.0)
    if values["salt"] is not None:
        values["salt"] *= GRAMS_OF_SALT
    # What is boiled at home is not without salt, and nobody knows how much is there.
    if row["category"] in COOKED_WITH_SALT and COOKED.search(row["description"]) and not WITH_SALT.search(row["description"]):
        values["salt"] = None
    # Every fat has some unsaturated. A row with a zero for all of it does not
    # know what the fat is made of, so neither is the saturated one true.
    if values["fat"] >= 1 and all(has.get(name) == 0 for name in UNSATURATED):
        values["saturated"] = None
    # Of nothing there is no part.
    for part, whole in (("saturated", "fat"), ("sugars", "carbs")):
        if values[part] is None and values[whole] == 0:
            values[part] = 0.0
    # Carbohydrates are what is left at USDA, sugars are measured: rarely they are more.
    if values["sugars"] is not None and values["sugars"] > values["carbs"]:
        values["sugars"] = values["carbs"] if values["sugars"] <= values["carbs"] + ROUNDING_PART else None
    return values


def counted(rows, parts, weight):
    """What 100 g of a food have that is made of `parts` and weighs `weight` when it is done."""
    total = {}
    for number, grams in parts:
        for name, value in values_of(rows, number).items():
            before = total.get(name, 0.0)
            total[name] = None if value is None or before is None else before + value * grams / 100
    return {name: value and value * 100 / weight for name, value in total.items()}


def source(rows, numbers):
    """Where it is from and that anybody may use it."""
    return f"USDA FoodData Central, {' and '.join(sorted({rows[number]['release'] for number in numbers}))}, CC0 1.0"


def checked(name, values, reason):
    """Can food have these values? The reason why the energy is not what one would count, mostly none."""
    eaten = values["protein"] + values["carbs"] + values["fat"]
    if eaten > 100 + ROUNDING:
        raise Wrong(f"{name}: nutrients weigh {eaten:.1f} g in 100 g")
    if values["saturated"] is not None and values["saturated"] > values["fat"] + 0.1:
        raise Wrong(f"{name}: more saturated fat than fat")
    energy = 4 * values["protein"] + 4 * values["carbs"] + 9 * values["fat"] + 2 * values["fiber"] + 7 * values["alcohol"]
    off = abs(energy - values["kcal"])
    # Without the alcohol, which the list does not have, it has to be explained.
    if values["alcohol"] > 0.5 and reason != "alkohol":
        raise Wrong(f"{name}: alcohol without a reason")
    if off <= ENERGY_SHARE * values["kcal"] or reason:
        return reason
    if off > ENERGY_LEAST:
        raise Wrong(f"{name}: {values['kcal']:.0f} kcal, counted {energy:.0f}")
    return f"rozdíl jen {off:.1f} kcal"


def flags_of(name, letters):
    """The column `flags` of the list: names of them, NONE, or nothing when it is not clear."""
    letters = [letter.strip() for letter in letters.split(",") if letter.strip()]
    if letters == [NONE_MARK]:
        return NONE
    if unknown := [letter for letter in letters if letter not in FLAGS]:
        raise Wrong(f"{name}: no flag {', '.join(unknown)}")
    return " ".join(FLAGS[letter] for letter in letters)


def food(name, others, grams, flags, values, **about):
    grams = int(grams)
    if not 1 <= grams <= 500:
        raise Wrong(f"{name}: a portion of {grams} g")
    if not 1 <= len(name) <= 100:
        raise Wrong(f"{name}: too long")
    others = [other.strip() for other in others.split(",") if other.strip()]
    rounded = {key: "" if value is None else round(value, DIGITS.get(key, 1)) for key, value in values.items()}
    return {"name": name, "others": ", ".join(others), "grams": grams, **rounded, "flags": flags_of(name, flags), **about}


def of_plain_word(foods, word, name, leaner):
    """What is wrong when `word` does not lead to `name`, or that has no more fat than the `leaner` ones; else None."""
    having = [one["name"] for one in foods if word in (other.casefold() for other in [one["name"], *one["others"].split(", ")])]
    # The search keeps the order of the tables.
    if having[:1] != [name]:
        return f"{word}: leads to {having or 'nothing'} instead of {name}"
    fat = {one["name"]: one["fat"] for one in foods}
    for other in filter(str.strip, leaner.split(";")):
        if other.strip() not in fat:
            return f"{word}: there is no {other.strip()}"
        if fat[name] <= fat[other.strip()]:
            return f"{word}: {name} has no more fat than {other.strip()}"
    return None


def basic_foods(rows):
    problems = []
    found = []

    def add(name, make):
        try:
            found.append(make())
        except Wrong as wrong:
            problems.append(f"{name}: {wrong}")

    def of_row(name, others, number, grams, flags, reason):
        values = values_of(rows, number, reason)
        reason = checked(name, values, reason)
        return food(name, others, grams, flags, {**values, "fat_high": values["fat"]}, kind="usda", rows=number, weight="",
                    usda=rows[number]["description"], source=source(rows, [number]), reason=reason)

    def of_recipe(name, others, grams, flags, upper, weight, parts):
        listed = [(number, float(amount)) for number, amount in (part.split(":") for part in parts.split())]
        values = counted(rows, listed, float(weight))
        reason = checked(name, values, "alkohol" if values["alcohol"] > 0.5 else "")
        high = values["fat"] * (1 + float(upper) / 100)
        if float(upper) > 0:
            # What is cooked is salted, and the tables do not say how much.
            values["salt"] = None
        return food(name, others, grams, flags, {**values, "fat_high": high}, kind="odhad", rows=parts, weight=weight,
                    usda="; ".join(f"{amount:g} g {rows[number]['description']}" for number, amount in listed),
                    source=source(rows, [number for number, _ in listed]), reason=reason)

    for parts in lines("foods.txt", 6):
        add(parts[0], lambda parts=parts: of_row(*parts))
    for parts in lines("recipes.txt", 7):
        add(parts[0], lambda parts=parts: of_recipe(*parts))
    names = {}
    for one in found:
        key = one["name"].casefold()
        if key in names:
            problems.append(f"{one['name']}: twice")
        names[key] = one
    problems += [problem for parts in lines("plain-words.txt", 3) if (problem := of_plain_word(found, *parts))]
    if problems:
        raise Wrong("\n".join(problems))
    return found


def for_pages(foods):
    """One line for a food; the pages take it apart in web/js/basic-foods.js."""
    letters = {name: letter for letter, name in FLAGS.items()}

    def line(one):
        high = "" if one["fat_high"] == one["fat"] else one["fat_high"]
        flags = NONE_MARK if one["flags"] == NONE else "".join(letters[flag] for flag in one["flags"].split())
        numbers = (one["grams"], one["kcal"], one["protein"], one["carbs"], one["fat"], high, one["fiber"], *(one[name] for name in DETAILS))
        texts = (f"{number:g}" if number != "" else "" for number in numbers)
        return "|".join([one["name"], one["others"], *texts, flags, "o" if one["kind"] == "odhad" else ""])

    text = "\n".join(line(one) for one in foods)
    if any(mark in text for mark in "`\\$"):
        raise Wrong("a character that cannot stand in the list of the pages")
    return (
        "// Made by tools/basic-foods/build.py, do not change by hand. Values of 100 g from\n"
        "// USDA FoodData Central (public domain, CC0); docs/zakladni-potraviny.md.\n"
        "// name|other names|usual grams|kcal|protein|carbs|fat|upper fat if higher|fiber|saturated fat|sugars|salt|flags, - for none of them|o for an estimate\n"
        f"export const LIST = `{text}`;\n"
    )


def with_new_flags():
    """The foods of the list as it is, with the flags that the tables have now."""
    flags = {parts[0]: parts[4] for parts in lines("foods.txt", 6)} | {parts[0]: parts[3] for parts in lines("recipes.txt", 7)}
    with LIST.open(encoding="utf-8", newline="") as file:
        foods = list(csv.DictReader(file, delimiter="\t", quoting=csv.QUOTE_NONE))
    if [one["name"] for one in foods] != list(flags):
        raise Wrong("The tables have other foods than the list, so the files of USDA are needed.")
    for one in foods:
        numbers = {key: float(one[key]) for key in ("grams", *NUMBERS) if one[key] != ""}
        one |= {key: int(value) if key in ("grams", "kcal") else value for key, value in numbers.items()}
        one["flags"] = flags_of(one["name"], flags[one["name"]])
    return foods


def main():
    is_only_flags = sys.argv[1:] == ["--flags"]
    if not is_only_flags and len(sys.argv) != 1 + len(SOURCES):
        sys.exit(__doc__)
    try:
        foods = with_new_flags() if is_only_flags else basic_foods(usda(sys.argv[1:]))
        pages = for_pages(foods)
    except Wrong as wrong:
        sys.exit(f"Nothing was written:\n{wrong}")
    with LIST.open("w", encoding="utf-8", newline="") as file:
        writer = csv.DictWriter(file, COLUMNS, extrasaction="ignore", lineterminator="\n", delimiter="\t", quoting=csv.QUOTE_NONE, quotechar=None)
        writer.writeheader()
        writer.writerows(foods)
    PAGES.write_text(pages, "utf-8")
    counts = {kind: sum(one["kind"] == kind for one in foods) for kind in ("usda", "odhad")}
    print(json.dumps({"foods": len(foods), **counts, "bytes for the pages": len(pages.encode())}))


if __name__ == "__main__":
    main()
