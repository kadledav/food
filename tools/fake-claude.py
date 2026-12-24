#!/usr/bin/env python3
"""A stand-in for the Claude Messages API, for development without a key.

    python3 tools/fake-claude.py [--port 8189] [--delay 2] [--fail STATUS]

Answers POST /v1/messages on 127.0.0.1 with invented food in the shape that
the request asks for: one meal, the dishes of a menu, a recipe, or the table on a package. Words in the note
choose special answers: `otazka` asks a question, `obal` returns a product from
a package, `odmitni` declines, `nesmysl` returns impossible values. A question
"Můžu tohle?" gets one dish, `listek` a menu of eight, `dlouhy listek` one of
twenty with some long names. A correction by a sentence halves the meal when it
has `pul` or `půl` in it, else it adds butter. A meal is prepared with 6 to 14 g of
fat that the photo does not show; `nasucho` in the note or in a correction has none,
`na oleji` in a correction makes it a tablespoon.

A recipe has the ingredients that the text says with an amount ("300 g kuřecích
prsou, 2 lžíce oleje") and that it knows a little; others are unknown. "pro 4" or
"4 porce" are its portions, "hotové 1200 g" what the finished food weighs. Without
any ingredient in the text, for example for a photo, it is a chicken risotto;
`nezname` adds an unknown ingredient to it.

A question that only reads a label gets biscuits: `necitelne` finds no table, `kj`
has the energy in kJ as if it were kcal, `chybi` has no fat, `porce` only the values
of a portion, `pochybne` no fat and too much energy, `mleko` a drink.

It logs only sizes. Standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


def item(name: str, grams: float, kcal: float, protein: float, carbs: float, fat: float, fat_high: float) -> dict:
    return {"name": name, "grams": grams, "kcal": kcal, "protein": protein, "carbs": carbs,
            "fat": fat, "fat_high": fat_high, "fiber": 2}


DISHES = [
    ("Smažený sýr s hranolky", [item("smažený sýr s hranolky", 400, 1010, 32, 80, 62, 75)],
     ["fried", "cream"], "Vyber raději jídlo, které není smažené."),
    ("Kuřecí prsa s rýží", [item("kuřecí prsa", 150, 200, 42, 0, 3, 6), item("rýže", 180, 235, 5, 50, 1, 2)],
     [], None),
    ("Hovězí guláš s knedlíkem", [item("guláš", 250, 330, 28, 12, 18, 24), item("knedlík", 150, 330, 10, 66, 2, 4)],
     ["fatty_meat", "spicy"], "Nech si omáčku dát zvlášť."),
    ("Zeleninová polévka", [item("polévka", 300, 95, 3, 13, 3, 5)], [], None),
]


def meal(note: str, diet: bool) -> dict:
    title, items, flags, _ = DISHES[len(note) % len(DISHES)]
    answer = {"title": title, "items": items, "confidence": "medium", "question": None, "label": None}
    if diet:
        answer["flags"] = flags
    if "otazka" in note:
        answer["question"] = {"text": "Je v omáčce smetana?", "options": ["ano", "ne", "nevím"]}
    if "obal" in note:
        answer["label"] = {"name": "Ovesné sušenky", "per_100": {
            "kcal": 452, "protein": 7.5, "carbs": 62, "fat": 18, "fiber": 6}}
    if "nesmysl" in note:
        answer["items"] = [item("zlato", 100, 99999, -5, 1, 1, 1)]
    return answer


def prepared(items: list[dict], dry: bool) -> list[dict]:
    """The first item gets the fat that the photo does not show, and says so."""
    items = [part | {"hidden_fat": None} for part in items]
    if not dry:
        first = items[0]
        items[0] = first | {"kcal": first["kcal"] + 54, "fat": first["fat"] + 6, "fat_high": first["fat_high"] + 14,
                            "hidden_fat": {"fat": 6, "fat_high": 14}}
    return items


def table(note: str) -> dict:
    if "necitelne" in note:
        return {"label": None}
    label = {"name": "Ovesné sušenky, Mlýnek", "amount": 100, "unit": "g", "prepared": False,
             "kj": 1891, "kcal": 452, "fat": 18, "saturated_fat": 8, "carbs": 62, "sugars": 24,
             "fiber": 6, "protein": 7.5, "salt": 0.6}
    if "mleko" in note:
        label |= {"name": "Polotučné mléko", "unit": "ml", "kj": 197, "kcal": 47, "fat": 1.5, "saturated_fat": 1,
                  "carbs": 4.8, "sugars": 4.8, "fiber": None, "protein": 3.4, "salt": 0.1}
    if "kj" in note:
        label["kcal"] = label["kj"]
    if "chybi" in note:
        label["fat"] = None
    if "pochybne" in note:
        label |= {"fat": 0, "saturated_fat": None}
    if "porce" in note:
        label = {key: value if isinstance(value, (str, bool, type(None))) else value / 4
                 for key, value in label.items()}
    return {"label": label}


def corrected(present: dict, sentence: str, diet: bool) -> dict:
    items = present["items"]
    fat = present.get("added_fat")
    added_fat = None
    if fat and "nasucho" in sentence:
        added_fat = {"fat": 0, "fat_high": 0}
    elif fat and "na oleji" in sentence:
        added_fat = {"fat": 13.5, "fat_high": 13.5}
    elif "půl" in sentence or "pul" in sentence:
        added_fat = fat and {key: value / 2 for key, value in fat.items()}
        items = [{key: value if key == "name" else value / 2 for key, value in part.items()} for part in items]
    else:
        items = [*items, item("máslo", 10, 75, 0, 0, 8, 8.5) | {"fiber": 0}]
    answer = {"title": present["title"], "items": items, "confidence": "medium"}
    if fat:
        answer["added_fat"] = added_fat
    if diet:
        answer["flags"] = present.get("flags", [])
    return answer


def one(title: str, grams: float, kcal: float, fat: float, fat_high: float, flags: list[str], tip: str | None) -> tuple:
    protein = round(grams * 0.07)
    carbs = max(0, round((kcal - 9 * fat - 4 * protein) / 4))
    return title, [item(title.lower(), grams, kcal, protein, carbs, fat, fat_high)], flags, tip


MENU = [
    *DISHES,
    one("Svíčková na smetaně se šesti knedlíky", 550, 890, 34, 46, ["cream"], "Nech si dát omáčku zvlášť."),
    one("Pečený losos s bramborovou kaší", 420, 610, 25, 33, [], "Kaši vyměň za vařené brambory."),
    one("Těstoviny s rajčatovou omáčkou", 400, 520, 9, 14, [], "Bez sypaného sýra."),
    one("Rizoto s houbami", 400, 560, 13, 21, ["cream"], None),
    one("Vepřový řízek s bramborovým salátem", 480, 920, 48, 60, ["fried", "fatty_meat"], "Řízek přírodní místo smaženého."),
    one("Grilovaná krůtí prsa na bylinkách s pečenou kořenovou zeleninou a lehkým jogurtovým přelivem", 430, 420, 7, 11,
        [], "Přeliv zvlášť."),
    one("Čočka na kyselo s vejcem a okurkou", 400, 480, 11, 15, ["bloating"], None),
    one("Hovězí vývar s játrovými knedlíčky a nudlemi", 330, 160, 5, 8, [], None),
    one("Pstruh pečený na másle", 350, 480, 22, 31, [], "Popros o pstruha bez másla."),
    one("Pomalu pečené trhané vepřové maso v domácí housce s barbecue omáčkou, cibulovými kroužky a steakovými hranolky",
        620, 1240, 61, 78, ["fried", "fatty_meat", "spicy"], "Hranolky vyměň za salát."),
    one("Kuřecí vývar", 300, 90, 2, 4, [], None),
    one("Pečené brambory s tvarohem", 400, 430, 8, 12, [], None),
    one("Tatarák s topinkami", 300, 760, 45, 56, ["fatty_meat", "fried"], None),
    one("Zeleninový salát s balkánským sýrem", 350, 330, 20, 27, [], "Zálivku zvlášť."),
    one("Špagety carbonara", 420, 870, 42, 54, ["cream", "fatty_meat"], None),
    one("Ovocný salát", 250, 150, 1, 1, [], None),
]


def menu(note: str, diet: bool, photo: bool) -> dict:
    if "listek" in note:
        chosen = MENU[:20 if "dlouhy" in note else 8]
    else:
        chosen = [MENU[len(note) % len(MENU)]]
    dishes = []
    for title, items, flags, tip in chosen:
        dish = {"title": title, "items": items, "tip": tip, "typical": len(chosen) > 1 or not photo}
        if diet:
            dish["flags"] = flags
        dishes.append(dish)
    return {"dishes": dishes}


# Stems of names with energy, protein, carbohydrates, fat and its upper estimate in 100 g.
FOODS = {
    "kuřecí": (110, 23, 0, 2, 3.5), "rýž": (350, 7, 78, 0.6, 0.8), "olej": (900, 0, 0, 100, 100),
    "másl": (740, 1, 1, 82, 83), "cibul": (40, 1, 9, 0.1, 0.2), "česnek": (140, 6, 30, 0.5, 0.6),
    "mrkev": (40, 1, 9, 0.2, 0.3), "brambor": (77, 2, 17, 0.1, 0.2), "mouk": (350, 10, 72, 1, 1.5),
    "smetan": (200, 3, 4, 20, 33), "sýr": (350, 25, 1, 28, 32), "hověz": (180, 21, 0, 10, 16),
    "vepřov": (220, 19, 0, 16, 25), "čočk": (330, 24, 55, 1.5, 2), "fazol": (330, 22, 55, 1.5, 2),
    "těstovin": (350, 12, 71, 1.5, 2), "rajč": (20, 1, 4, 0.2, 0.3), "vejc": (150, 13, 1, 11, 12),
    "mlék": (47, 3.4, 4.8, 1.5, 1.6), "vod": (0, 0, 0, 0, 0), "sůl": (0, 0, 0, 0, 0), "sol": (0, 0, 0, 0, 0),
    "pepř": (0, 0, 0, 0, 0), "koření": (0, 0, 0, 0, 0), "bylin": (0, 0, 0, 0, 0),
}
MEASURES = {"kg": 1000, "g": 1, "dkg": 10, "l": 1000, "ml": 1, "dl": 100, "lžíce": 14, "lžic": 14, "lžička": 5,
            "lžičky": 5, "hrnek": 250, "hrnky": 250, "ks": 60}
INGREDIENT = re.compile(r"(\d+(?:[.,]\d+)?)\s*(" + "|".join(sorted(MEASURES, key=len, reverse=True)) + r")\s+([^\d,;\n]+)")


def recipe(note: str, diet: bool) -> dict:
    items, unknown = [], []
    for amount, measure, name in INGREDIENT.findall(note.lower()):
        grams = float(amount.replace(",", ".")) * MEASURES[measure]
        values = next((values for stem, values in FOODS.items() if stem in name), None)
        if values is None:
            unknown.append(name.strip())
        else:
            kcal, protein, carbs, fat, fat_high = (round(value * grams / 100, 1) for value in values)
            items.append(item(name.strip(), grams, kcal, protein, carbs, fat, fat_high) | {"fiber": 0})
    if not items:
        items = [item("kuřecí prsa", 400, 440, 92, 0, 8, 14), item("rýže", 250, 875, 18, 195, 1.5, 2),
                 item("olej", 30, 270, 0, 0, 30, 30) | {"fiber": 0}, item("cibule", 100, 40, 1, 9, 0.1, 0.2)]
        unknown.append("houby") if "nezname" in note else None
    if "nesmysl" in note:
        items = [item("zlato", 100, 99999, -5, 1, 1, 1)]
    portions = re.search(r"pro (\d+)|(\d+) porc", note.lower())
    cooked = re.search(r"hotov\S*\s+(\d+)\s*g", note.lower())
    answer = {
        "title": "Kuřecí rizoto" if any("kuřecí" in part["name"] for part in items) else "Jídlo z hrnce",
        "items": items, "unknown": unknown, "confidence": "medium",
        "portions": int(portions[1] or portions[2]) if portions else None,
        "cooked_grams": int(cooked[1]) if cooked else None,
    }
    if diet:
        answer["flags"] = ["cream"] if "smetan" in note.lower() else []
    return answer


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    options: argparse.Namespace

    def do_POST(self) -> None:
        length = int(self.headers.get("Content-Length", 0))
        request = json.loads(self.rfile.read(length))
        time.sleep(self.options.delay)
        if self.options.fail:
            self.reply(self.options.fail, {"type": "error", "error": {"type": "api_error", "message": "fake"}})
            return
        content = request["messages"][0]["content"]
        data = json.loads(content[-1]["text"])
        note = data.get("note", "")
        schema = request["output_config"]["format"]["schema"]
        kind = "meal"
        if "label" in schema["properties"] and "items" not in schema["properties"]:
            kind = "label"
            answer = table(note)
        elif "dishes" in schema["properties"]:
            kind = "menu"
            answer = menu(note, "flags" in json.dumps(schema), len(content) > 1)
        elif "portions" in schema["properties"]:
            kind = "recipe"
            answer = recipe(note, "flags" in schema["properties"])
        elif "correction" in data:
            note = data["correction"]
            answer = corrected(data["present"], note, "flags" in schema["properties"])
        else:
            answer = meal(note, "flags" in schema["properties"])
            if "hidden_fat" in schema["properties"]["items"]["items"]["properties"]:
                answer["items"] = prepared(answer["items"], "nasucho" in note or answer["label"])
        print(f"{request['model']}: {length} bytes, {kind}", flush=True)
        self.reply(200, {
            "id": "msg_fake", "type": "message", "role": "assistant", "model": request["model"],
            "content": [{"type": "text", "text": json.dumps(answer, ensure_ascii=False)}],
            "stop_reason": "refusal" if "odmitni" in note else "end_turn", "stop_sequence": None,
            "usage": {"input_tokens": 1, "output_tokens": 1},
        })

    def reply(self, status: int, body: dict) -> None:
        data = json.dumps(body).encode()
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *_: object) -> None:
        pass


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--port", type=int, default=8189)
    parser.add_argument("--delay", type=float, default=2, help="seconds before an answer")
    parser.add_argument("--fail", type=int, default=0, help="answer everything with this HTTP status")
    Handler.options = parser.parse_args()
    server = ThreadingHTTPServer(("127.0.0.1", Handler.options.port), Handler)
    print(f"fake Claude API on http://127.0.0.1:{Handler.options.port}", flush=True)
    server.serve_forever()


if __name__ == "__main__":
    main()
