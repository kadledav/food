#!/usr/bin/env python3
"""A stand-in for Open Food Facts, for development and the demo.

    python3 tools/fake-products.py [--port 8191] [--delay 0.6] [--fail STATUS]

Answers GET /api/v3.6/product/CODE on 127.0.0.1 with invented products. Start
the app with FOOD_OPEN_FOOD_FACTS_URL=http://127.0.0.1:8191. The codes:

    8590000000015  yogurt, a small package, all is fine; "krémový" may be anything, so its flags are asked for
    8590000000022  biscuits with a serving, a lot of fat
    8590000000039  lemonade in millilitres
    8590000000046  ham without its fat: it has to be filled in
    8590000000053  muesli with kJ typed in as kcal
    8590000000060  spread with more fat than 100 g: thrown away and missing
    8590000000077  soup with the values of a serving given for 100 g
    8590000000084  only a name
    8590000000091  the server fails (500)
    8590000000107  too many questions (429), then nobody is asked for a minute
    8590000000114  no answer in time
    8590000000121  yogurt with 0 g of fat and the energy of 3 g
    8590000000138  soup with the values of the prepared food, a bowl has 250 g
    8590000000152  cocoa with the values of the prepared drink, its serving is of the powder
    8590000000169  beer without its alcohol: the category explains the energy
    8590000000176  fruit puree with kJ typed in as kcal and no proof of it: the energy and the fat are missing
    8590000000183  milk with the same number as kJ and kcal: it is converted
    8590000000190  yogurt whose categories settle that it is plain: nothing to ask
    8590000000206  crisps: evidently fried, so nothing is asked
    8590000000213  yogurt with a wrong category of crisps: the flags stay unknown
    8590000000220  milk with 0 g of fat and too much energy: known to be no alcohol
    8590000000145  spread with more saturated fat than fat: the fat is missing
    20000011       a chocolate bar with a short code

The app asks at most 6 times a minute for one user and 10 times for all.

Searching by words (POST /search) finds these products and some more that have
no barcode page, see SHELF. The first word decides about some failures:

    pomalu         no answer for 30 seconds
    chyba          the server fails
    dost           too many requests
    nesmysl        half of an answer
    hodne          an answer that is too large

The app searches at most 5 times a minute for one user and 8 times for all.

Any other code is not known. Standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import time
import unicodedata
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

PATH = "/api/v3.6/product/"
SEARCH_PATH = "/search"
MAX_QUESTION = 100_000
SLOW = "8590000000114"
FAILURES = {"8590000000091": 500, "8590000000107": 429}


def nutrient_set(per: str, kcal: float | None, protein: float | None, carbs: float | None, fat: float | None,
                 saturated: float | None, sugars: float | None, salt: float | None, fiber: float | None = None) -> dict:
    values = {"energy-kcal": kcal, "proteins": protein, "carbohydrates": carbs, "fat": fat,
              "saturated-fat": saturated, "sugars": sugars, "salt": salt, "fiber": fiber}
    nutrients = {name: {"value": value, "source": "packaging", "unit": "kcal" if name == "energy-kcal" else "g"}
                 for name, value in values.items() if value is not None}
    return {"per": per, "preparation": "as_sold", "source": "packaging", "nutrients": nutrients}


def with_kj(values: dict, kj: float) -> dict:
    values["nutrients"]["energy-kj"] = {"value": kj, "source": "packaging", "unit": "kJ"}
    return values


def product(name: str, brand: str, size: float, unit: str, values: dict | None, serving: float | None = None,
            others: list[dict] | None = None, categories: list[str] | None = None) -> dict:
    found = {"product_name": name, "product_name_cs": name, "brands": brand, "quantity": f"{size:g} {unit}",
             "product_quantity": size, "product_quantity_unit": unit, "categories_tags": categories or []}
    if serving:
        found |= {"serving_quantity": serving, "serving_quantity_unit": unit}
    if values:
        found["nutrition"] = {"aggregated_set": values, "input_sets": [values, *(others or [])]}
    return found


SOUP = (48, 1.4, 7.2, 1.5, 0.6, 1.1, 0.9)
PLAIN_YOGURT = ["en:dairies", "en:yogurts", "en:plain-yogurts"]
PRODUCTS = {
    "8590000000015": product("Bílý jogurt krémový 3 %", "Luční", 150, "g",
                             nutrient_set("100g", 66, 4.1, 5.2, 3, 1.9, 5.2, 0.1)),
    "8590000000022": product("Máslové sušenky", "Mlýnek", 400, "g",
                             nutrient_set("100g", 498, 6.2, 63, 24, 15, 22, 0.8, 2.5), serving=25),
    "8590000000039": product("Citronová limonáda", "Bublina", 500, "ml",
                             nutrient_set("100ml", 38, 0, 9.3, 0, 0, 9.3, 0.02)),
    "8590000000046": product("Šunka od kosti", "Podhorská", 100, "g",
                             nutrient_set("100g", 112, 20, 1, None, None, 0.8, 2.1)),
    "8590000000053": product("Ovocné müsli", "Mlýnek", 500, "g",
                             nutrient_set("100g", 1540, 9.5, 62, 7, 1.2, 20, 0.2, 8), serving=50),
    "8590000000060": product("Lískooříšková pomazánka", "Oříšek", 350, "g",
                             nutrient_set("100g", 540, 6, 55, 330, 11, 50, 0.1), serving=15),
    "8590000000077": product("Hrášková polévka", "Hrnek", 300, "g", nutrient_set("100g", *SOUP), serving=300,
                             others=[nutrient_set("serving", *SOUP) | {"per_quantity": 300, "per_unit": "g"}]),
    "8590000000084": product("Rýžové chlebíčky", "Mlýnek", 130, "g", None),
    "8590000000121": product("Jogurt bez viny", "Luční", 500, "g",
                             nutrient_set("100g", 66, 4.1, 5.2, 0, None, 5.2, 0.1)),
    "8590000000138": product("Instantní polévka", "Hrnek", 60, "g",
                             nutrient_set("100g", 40, 1, 6, 1.4, 0.7, 0.8, 0.9) | {"preparation": "prepared"}, serving=250),
    "8590000000152": product("Kakao", "Kakaovka", 200, "g",
                             nutrient_set("100g", 76, 3.4, 9.5, 2.5, 1.6, 9.3, 0.1) | {"preparation": "prepared"},
                             serving=20),
    "8590000000169": product("Světlý ležák", "Bublina", 500, "ml",
                             nutrient_set("100ml", 43, 0.5, 3.6, 0, 0, 0, 0.01),
                             categories=["en:beverages", "en:alcoholic-beverages", "en:beers"]),
    "8590000000176": product("Ovocná přesnídávka", "Oříšek", 190, "g",
                             nutrient_set("100g", 293, 0.5, 17, 0, 0, 15, 0.01)),
    "8590000000183": product("Polotučné mléko", "Luční", 1000, "ml", with_kj(
                             nutrient_set("100ml", 197, 3.4, 4.8, 1.5, 1, 4.8, 0.1), 197)),
    "8590000000190": product("Selský jogurt", "Luční", 200, "g",
                             nutrient_set("100g", 66, 4.1, 5.2, 3, 1.9, 5.2, 0.1), categories=PLAIN_YOGURT),
    "8590000000206": product("Solené brambůrky", "Mlýnek", 70, "g",
                             nutrient_set("100g", 536, 6, 50, 34, 3, 0.5, 1.3, 4),
                             categories=["en:snacks", "en:salty-snacks", "en:crisps", "en:potato-crisps"]),
    "8590000000213": product("Jogurt nebo brambůrky", "Luční", 150, "g",
                             nutrient_set("100g", 66, 4.1, 5.2, 3, 1.9, 5.2, 0.1),
                             categories=[*PLAIN_YOGURT, "en:crisps"]),
    "8590000000220": product("Mléko bez viny", "Luční", 1000, "ml",
                             nutrient_set("100ml", 64, 3.4, 4.8, 0, None, 4.8, 0.1),
                             categories=["en:dairies", "en:milks"]),
    "8590000000145": product("Kakaový krém", "Oříšek", 350, "g",
                             nutrient_set("100g", 300, 5, 20, 0, 15, 18, 0.1), serving=15),
    "20000011": product("Hořká čokoláda", "Kakaovka", 40, "g",
                        nutrient_set("100g", 566, 7.8, 42, 38, 23, 38, 0.02, 11)),
}


def shelf(name: str, brand: str, size: str, kcal: float | None, fat: float | None, **others: float) -> dict:
    values = {"energy-kcal": kcal, "fat": fat, **{key.replace("_", "-"): value for key, value in others.items()}}
    return {"product_name": name, "brands": [f"xx:{brand}"], "quantity": size, "countries": ["en:czech-republic"],
            "nutriments": {f"{key}_100g": value for key, value in values.items() if value is not None}}


def found_as(code: str) -> dict:
    """A product of PRODUCTS as a search has it."""
    known = PRODUCTS[code]
    size = f"{known['product_quantity']:g} {known['product_quantity_unit']}"
    nutrients = known.get("nutrition", {}).get("aggregated_set", {}).get("nutrients", {})
    values = {name: nutrient["value"] for name, nutrient in nutrients.items()}
    return shelf(known["product_name"], known["brands"], size, values.pop("energy-kcal", None), values.pop("fat", None),
                 **values) | {"code": code, "product_quantity_unit": known["product_quantity_unit"]}


# What stands there only to be found; opened, nobody knows it.
SHELF = [
    {"code": "8590000001012"} | shelf("Jogurt jahoda bez laktózy, se živými kulturami a s příchutí lesních plodů",
                                      "statek-pod-horou", "4 x 125 g", 88, 2.6, proteins=3.4, carbohydrates=12.4),
    {"code": "8590000001029"} | shelf("Jogurt řeckého typu 0 %", "lucni", "140 g", 57, 0, proteins=10, carbohydrates=4),
    {"code": "8590000001036"} | shelf("Jogurt smetanový", "horska-mlekarna", "150 g", 118, 10, proteins=3, carbohydrates=4),
    {"code": "8590000001043"} | shelf("Jogurt borůvka", "horska-mlekarna", "", None, None),
]


def searched(query: str) -> list[dict]:
    """The typed words begin the brackets of a query; the app itself leaves out what does not fit them."""
    words = [word.lower() for word in re.findall(r"\((\w+) OR \1~", query)]
    everything = [found_as(code) for code in PRODUCTS] + SHELF
    return [one for one in everything if any(plain(word)[:4] in plain(f"{one['product_name']} {one['brands']}") for word in words)]


def plain(text: str) -> str:
    return "".join(letter for letter in unicodedata.normalize("NFD", text.lower()) if not unicodedata.combining(letter))


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    options: argparse.Namespace

    def do_GET(self) -> None:
        path = urlsplit(self.path).path
        code = path.removeprefix(PATH)
        time.sleep(30 if code == SLOW else self.options.delay)
        failure = self.options.fail or FAILURES.get(code)
        if failure:
            self.reply(failure, {"status": "failure"})
        elif code in PRODUCTS:
            self.reply(200, {"code": code, "status": "success", "result": {"id": "product_found"},
                             "product": PRODUCTS[code] | {"code": code}})
        else:
            self.reply(404, {"code": code, "status": "failure", "result": {"id": "product_not_found"}})

    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length") or 0)
        if urlsplit(self.path).path != SEARCH_PATH or length > MAX_QUESTION:
            self.close_connection = True
            self.reply(404, {})
            return
        query = json.loads(self.rfile.read(length))["q"]
        time.sleep(30 if query.startswith("(pomalu ") else self.options.delay)
        failure = self.options.fail or (500 if query.startswith("(chyba ") else 429 if query.startswith("(dost ") else 0)
        if failure:
            self.reply(failure, {"detail": "failure"})
        elif query.startswith("(nesmysl "):
            self.send(200, b'{"hits": [{"code": ')
        elif query.startswith("(hodne "):
            self.reply(200, {"hits": [], "debug": "x" * 1_000_000})
        else:
            self.reply(200, {"hits": searched(query), "is_count_exact": True})

    def reply(self, status: int, body: dict) -> None:
        self.send(status, json.dumps(body, ensure_ascii=False).encode())

    def send(self, status: int, data: bytes) -> None:
        try:
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)
        except (BrokenPipeError, ConnectionResetError):
            # The app did not wait any longer.
            self.close_connection = True

    def log_message(self, *_: object) -> None:
        pass


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--port", type=int, default=8191, help="0 takes a free one and says which")
    parser.add_argument("--delay", type=float, default=0.6, help="seconds before an answer")
    parser.add_argument("--fail", type=int, default=0, help="answer everything with this HTTP status")
    Handler.options = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", Handler.options.port), Handler)
    print(f"fake Open Food Facts on http://127.0.0.1:{server.server_port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
