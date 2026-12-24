#!/usr/bin/env python3
"""Sends what a shortcut of an iPhone would, to try the server without a phone.

    export FOOD_SHORTCUT_KEY=...      a key from the settings of the app
    python3 tools/try-shortcut.py https://food.example.com meal photo.jpg
    python3 tools/try-shortcut.py URL meal --note "dva rohlíky"
    python3 tools/try-shortcut.py URL question photo.jpg
    python3 tools/try-shortcut.py URL weight "81,5 kg" --taken 2026-03-01T07:00:00+01:00
    python3 tools/try-shortcut.py URL today

A meal and a weight are really written and an estimate costs what it costs in
the app. The photo is made smaller as in docs/zkratky.md by ImageMagick or, on
a Mac, sips; sips does not turn a photo that only says how it was held. Without
both, give a small JPEG and its thumbnail (--thumb), which are sent as they are.

Ends with 0 when it was done, with 1 when it was refused or there was no answer.

The key comes only from the environment, is never printed and goes to no other
address, not even when the server redirects. Standard library only.
"""

from __future__ import annotations

import argparse
import base64
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

KEY = "FOOD_SHORTCUT_KEY"
REQUESTS = {"meal": "POST", "question": "POST", "weight": "PUT", "today": "GET"}
# The longest side and the quality of the photo and of its thumbnail.
PHOTO, THUMB = (1280, 70), (320, 50)
# Longer than the 20 seconds for which the server waits.
TIMEOUT = 60


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """The key would go along."""

    def redirect_request(self, *_):
        return None


def smaller(photo: Path, side: int, quality: int) -> bytes:
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder) / "out.jpg"
        if magick := shutil.which("magick") or (sys.platform != "win32" and shutil.which("convert")):
            command = [magick, str(photo), "-auto-orient", "-resize", f"{side}x{side}>", "-strip",
                       "-quality", str(quality), str(out)]
        elif sips := shutil.which("sips"):
            command = [sips, "-Z", str(side), "-s", "format", "jpeg", "-s", "formatOptions", str(quality),
                       str(photo), "--out", str(out)]
        else:
            sys.exit("Neither ImageMagick nor sips is here: give a small JPEG and --thumb.")
        done = subprocess.run(command, capture_output=True, text=True, timeout=60)
        if done.returncode != 0 or not out.is_file():
            sys.exit(f"The photo cannot be made smaller: {(done.stderr or done.stdout).strip()[-300:]}")
        return out.read_bytes()


def encoded(picture: bytes) -> str:
    """As the action does it: lines of 76 characters."""
    return base64.encodebytes(picture).decode().strip().replace("\n", "\r\n")


def body_of(args: argparse.Namespace) -> dict | None:
    if args.what == "today":
        return None
    when = {"date" if args.what == "weight" else "taken": args.taken} if args.taken else {}
    if args.what == "weight":
        return {"kg": args.thing, **when}
    body = {"note": args.note} if args.note else {}
    if args.thing:
        photo = Path(args.thing)
        if not photo.is_file():
            sys.exit(f"There is no photo {photo}.")
        large = photo.read_bytes() if args.thumb else smaller(photo, *PHOTO)
        small = args.thumb.read_bytes() if args.thumb else smaller(photo, *THUMB)
        print(f"photo {len(large) / 1024:.0f} kB of 600, thumbnail {len(small) / 1024:.0f} kB of 40")
        body |= {"photo": encoded(large), "thumb": encoded(small)}
    # A question has no time.
    return body | when if args.what == "meal" else body


def send(url: str, method: str, key: str, body: dict | None) -> tuple[int, bytes]:
    data = None if body is None else json.dumps(body).encode()
    headers = {"Authorization": f"Bearer {key}", "Content-Type": "application/json",
               "User-Agent": "BackgroundShortcutRunner (try-shortcut.py)"}
    request = urllib.request.Request(url, data, headers, method=method)
    try:
        with urllib.request.build_opener(NoRedirect).open(request, timeout=TIMEOUT) as answer:
            return answer.status, answer.read()
    except urllib.error.HTTPError as error:
        with error:
            return error.code, error.read()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("url", help="address of the app, without /api")
    parser.add_argument("what", choices=REQUESTS)
    parser.add_argument("thing", nargs="?", help="the photo, or the weight")
    parser.add_argument("--note", help="what it is, instead of a photo or with it")
    parser.add_argument("--taken", help="ISO 8601 time of the photo or the weight, else now")
    parser.add_argument("--thumb", type=Path, help="JPEG thumbnail; then both pictures go as they are")
    args = parser.parse_args()
    if args.what == "weight" and not args.thing:
        parser.error("a weight is needed")
    if args.what in ("meal", "question") and not (args.thing or args.note):
        parser.error("a photo or --note is needed")
    if not args.url.startswith(("http://", "https://")):
        parser.error("the address begins with https:// or http://")
    key = os.environ.get(KEY, "").strip()
    if not (key.isascii() and key.isalnum()):
        sys.exit(f"Put the key from the settings of the app into {KEY}.")
    url = f"{args.url.rstrip('/')}/api/quick/{args.what}"
    body = body_of(args)
    start = time.monotonic()
    try:
        status, answer = send(url, REQUESTS[args.what], key, body)
    except OSError as error:
        sys.exit(f"No answer from {url}: {error}")
    print(f"status {status} after {time.monotonic() - start:.1f} s")
    # A refusal of the app has the status 200 and says so by itself.
    try:
        said = json.loads(answer)
        print(f"notification: {said.pop('message')}")
        done = said.get("ok") is True
    except (ValueError, KeyError, AttributeError, TypeError):
        print("The answer has no message, is this the address of the app?")
        return 1
    if said:
        print(json.dumps(said, ensure_ascii=False))
    return 0 if status == 200 and done else 1


if __name__ == "__main__":
    sys.exit(main())
