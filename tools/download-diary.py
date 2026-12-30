#!/usr/bin/env python3
"""Downloads the meals of a diary with their photos, to see where the estimates are wrong.

    export FOOD_READING_KEY=...       a key from Nastavení, Přístup ke čtení
    python3 tools/download-diary.py https://food.example.com ~/food-diary
    python3 tools/download-diary.py URL FOLDER --key-file key.txt --from 2026-03-01 --to 2026-03-31

The folder gets entries.json, a list as the server gives it (docs/api.md, "Reading
with a key"), and photos/. Each entry has also `photo_files`, where its photos are.
What was interrupted goes on where it ended when it is run again, also with a new
key; photos that are there already are not downloaded again, and entries.json is
always a whole one. A folder is of one account: another needs its own.

THE FOLDER HOLDS PERSONAL DATA. Keep it out of any repository, of folders that
are shared and of the cloud, and delete it when it is not needed. It is made for
you only (mode 700), and this program refuses to write into a git repository.

The key is read from the environment or from a file that nobody else may read,
never from an argument, and is never printed. It goes only to the given address,
over https (or to this very computer), and to no other when the server redirects.
Standard library only.
"""

from __future__ import annotations

import argparse
import datetime
import http.client
import json
import os
import re
import stat
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from collections.abc import Callable
from pathlib import Path
from typing import NoReturn

KEY = "FOOD_READING_KEY"
LOCAL = {"localhost", "127.0.0.1", "::1"}
# The server answers a year at once at most.
MOST_DAYS = 366
FIRST_DAY = datetime.date(2000, 1, 1)
TIMEOUT = 60
# Before the next tries: the server allows only so many requests in a minute.
PAUSES = (1, 2, 5, 15, 15, 15, 15)
MOST_BYTES = 64 * 1024 * 1024
IGNORED = ".gitignore"


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """The key would go along."""

    def redirect_request(self, *_):
        return None


class Gone(Exception):
    """There is no such photo any more."""


def senseless(what: str) -> NoReturn:
    """`what` is only our own words: nothing that a server says is printed as it is."""
    sys.exit(f"This is no answer of the app ({what}). "
             "Is it its address, and does it have Přístup ke čtení in its settings?")


def printable(error: Exception) -> str:
    """What happened, without anything that would command the terminal."""
    text = str(error) or type(error).__name__
    return "".join(sign if sign.isprintable() else "?" for sign in text[:200])


def is_whole_json(data: bytes) -> bool:
    try:
        json.loads(data)
    except (ValueError, RecursionError):
        return False
    return True


def is_whole_photo(data: bytes) -> bool:
    return data.startswith(b"\xff\xd8") and data.endswith(b"\xff\xd9")


class Page:
    """Entries as the server gives them; what is used of them here has its shape."""

    def __init__(self, data: bytes):
        try:
            page = json.loads(data)
        except (ValueError, RecursionError):
            senseless("no JSON")
        if not isinstance(page, dict) or type(page.get("account")) is not int:
            senseless("it does not say whose diary it is")
        self.account: int = page["account"]
        self.next: str | None = page.get("next")
        if self.next is not None and not (isinstance(self.next, str) and re.fullmatch(r"[0-9:,-]{1,60}", self.next)):
            senseless("a strange place of the next page")
        self.entries: list[dict] = page.get("entries")
        if not isinstance(self.entries, list) or not all(map(self._is_entry, self.entries)):
            senseless("a strange entry")

    @classmethod
    def _is_entry(cls, entry) -> bool:
        if not isinstance(entry, dict) or "estimate" not in entry:
            return False
        if not re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", str(entry.get("date"))):
            return False
        estimate = entry["estimate"]
        if estimate is None:
            return True
        photos = estimate.get("photos") if isinstance(estimate, dict) else None
        return isinstance(photos, list) and all(map(cls._is_photo, photos))

    @staticmethod
    def _is_photo(photo) -> bool:
        """They become names of files."""
        return (isinstance(photo, dict)
                and type(photo.get("id")) is int and photo["id"] >= 0
                and isinstance(photo.get("version"), str)
                and re.fullmatch(r"[0-9A-Za-z]{1,64}", photo["version"]) is not None
                and isinstance(photo.get("large"), bool))


class Server:
    def __init__(self, url: str, key: str):
        wrong = "Give only the address of the app, like https://food.example.com."
        try:
            parts = urllib.parse.urlsplit(url)
            _ = parts.port
        except ValueError:
            sys.exit(wrong)
        is_local = parts.hostname in LOCAL
        if parts.scheme != "https" and not (parts.scheme == "http" and is_local):
            sys.exit("The address must begin with https://, the key and the diary go there.")
        if not parts.hostname or parts.username or parts.password or parts.query or parts.fragment:
            sys.exit(wrong)
        self.url = f"{parts.scheme}://{parts.netloc}{parts.path.rstrip('/')}"
        self._key = key
        # A proxy would read what goes to this computer without encryption.
        proxy = [urllib.request.ProxyHandler({})] if is_local else []
        self._opener = urllib.request.build_opener(NoRedirect, *proxy)

    def get(self, path: str, is_whole: Callable[[bytes], bool]) -> bytes:
        """`is_whole` is asked when nothing else says whether all of the answer came."""
        request = urllib.request.Request(f"{self.url}/api/read/{path}", headers={
            "Authorization": f"Bearer {self._key}", "User-Agent": "food download-diary.py"})
        for pause in (*PAUSES, None):
            try:
                with self._opener.open(request, timeout=TIMEOUT) as answer:
                    # Reading only ends when the connection does, also too early.
                    length, is_chunked = answer.length, answer.chunked
                    data = answer.read(MOST_BYTES + 1)
                    if len(data) > MOST_BYTES:
                        sys.exit("The server sends more than a diary may have.")
                    if len(data) == length or is_chunked or length is None and is_whole(data):
                        return data
                problem = "the answer did not come whole"
                if length is None:
                    problem += ", and a proxy hides how long it is"
            except urllib.error.HTTPError as error:
                with error:
                    status = error.code
                if status == 401:
                    sys.exit("The key does not hold: it has ended, was deleted, or the password was changed.")
                if status == 404:
                    raise Gone from None
                if status != 429 and status < 500:
                    sys.exit(f"The server refused it with the status {status}. Is it the address of the app?")
                problem = f"status {status}"
            except (OSError, http.client.HTTPException, ValueError) as error:
                problem = printable(error)
            if pause:
                print(f"  {problem}, trying again in {pause} s", file=sys.stderr)
                time.sleep(pause)
        sys.exit(f"No answer ({problem}). Run it again later, it goes on where it ended.")

    def page(self, start: datetime.date, end: datetime.date, after: str | None = None) -> Page:
        query = {"from": start, "to": end} | ({"after": after} if after else {})
        try:
            return Page(self.get(f"entries?{urllib.parse.urlencode(query)}", is_whole_json))
        except Gone:
            senseless("status 404")

    def account(self) -> int:
        """Whose diary the key opens."""
        return self.page(FIRST_DAY, FIRST_DAY).account


def key_of(file: Path | None) -> str:
    if file is None:
        key = os.environ.get(KEY, "")
    else:
        try:
            with open(file, encoding="ascii") as opened:
                about = os.fstat(opened.fileno())
                if not stat.S_ISREG(about.st_mode) or about.st_mode & 0o077:
                    sys.exit(f"Others can read {file}. Make it yours only: chmod 600, and better make a new key.")
                key = opened.read(1000)
        except (OSError, UnicodeDecodeError):
            sys.exit(f"The key cannot be read from {file}.")
    key = key.strip()
    # What it was is not said: it may be nearly the right one.
    if not re.fullmatch(r"[0-9a-f]{64}", key):
        sys.exit(f"There is no key: put the one from the settings of the app into {KEY} or into --key-file.")
    return key


def prepared(folder: Path) -> Path:
    """The folder, only for its owner and out of any repository."""
    folder = folder.expanduser().resolve()
    for above in (folder, *folder.parents):
        if (above / ".git").exists():
            sys.exit(f"{above} is a git repository, and a diary must stay out of any. Choose another folder.")
    if not folder.parent.is_dir():
        sys.exit(f"There is no folder {folder.parent} to make it in.")
    if not folder.exists():
        folder.mkdir(mode=0o700)
    elif not folder.is_dir():
        sys.exit(f"{folder} is no folder.")
    elif folder.stat().st_mode & 0o077:
        sys.exit(f"Others can get into {folder}. Make it yours only: chmod 700, or choose a new folder.")
    elif {file.name for file in folder.iterdir()} - {IGNORED} and not (folder / Diary.MARK).exists():
        sys.exit(f"There is something else in {folder}. Choose a new folder.")
    # Should somebody make a repository of it one day.
    (folder / IGNORED).write_text("*\n")
    return folder


def replace(file: Path, data: bytes) -> None:
    """The file is a whole one at any time."""
    part = file.with_name(file.name + ".part")
    part.write_bytes(data)
    part.replace(file)


class Diary:
    """What is in the folder, and how far it is."""

    MARK = "progress.json"

    def __init__(self, folder: Path, account: int, wanted: dict):
        self.folder = folder
        self.progress = folder / self.MARK
        self.collected = folder / "entries.part.jsonl"
        self.photos = folder / "photos"
        stored = self._stored()
        if stored and stored["account"] != account:
            sys.exit(f"In {folder} is the diary of another account. Choose another folder for this one.")
        self.photos.mkdir(mode=0o700, exist_ok=True)
        if stored and stored["wanted"] == wanted and not stored["done"] and self.collected.exists():
            self.state = stored
            # Of a page that was not written whole.
            os.truncate(self.collected, stored["bytes"])
        else:
            self.state = {"account": account, "wanted": wanted, "done": False,
                          "from": wanted["from"], "after": None, "bytes": 0}
            self.collected.write_bytes(b"")
            self._save()

    def _stored(self) -> dict | None:
        """How far it was; `None` in a new folder."""
        if not self.progress.exists():
            return None
        try:
            stored = json.loads(self.progress.read_text())
            if stored.keys() >= {"account", "wanted", "done", "from", "after", "bytes"}:
                return stored
        except (ValueError, AttributeError):
            pass
        sys.exit(f"{self.progress} is damaged, so nobody knows whose diary it is. Choose a new folder.")

    def _save(self) -> None:
        replace(self.progress, json.dumps(self.state).encode())

    def add(self, entries: list, start: str, after: str | None) -> None:
        """A page, and where the next one begins."""
        with open(self.collected, "ab") as file:
            for entry in entries:
                file.write(json.dumps(entry, ensure_ascii=False).encode(errors="replace") + b"\n")
            file.flush()
            os.fsync(file.fileno())
            self.state["bytes"] = file.tell()
        self.state |= {"from": start, "after": after}
        self._save()

    def finish(self) -> int:
        part = self.folder / "entries.json.part"
        count = 0
        with open(self.collected, "rb") as lines, open(part, "wb") as file:
            file.write(b"[")
            for line in lines:
                file.write((b",\n" if count else b"\n") + line.rstrip(b"\n"))
                count += 1
            file.write(b"\n]\n")
        part.replace(self.folder / "entries.json")
        self.state |= {"done": True}
        self._save()
        self.collected.unlink()
        return count

    def photo(self, server: Server, photo: dict) -> str | None:
        """The large one, or the small one when that is all that is left."""
        number, version = photo["id"], photo["version"]
        for size in ("large", "small"):
            file = self.photos / f"{number}-{version}-{size}.jpg"
            # A large one from before is worth more than what the server has now.
            if not file.exists():
                if size == "large" and not photo["large"]:
                    continue
                try:
                    data = server.get(f"photos/{number}/{size}/{version}", is_whole_photo)
                except Gone:
                    continue
                if not data.startswith(b"\xff\xd8"):
                    senseless("something else than a photo")
                replace(file, data)
            return str(file.relative_to(self.folder))
        return None


def day(text: str) -> datetime.date:
    return datetime.date.fromisoformat(text)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("url", help="address of the app, without /api")
    parser.add_argument("folder", type=Path, help="where to; made when it is not there")
    parser.add_argument("--key-file", type=Path, help=f"file with the key, instead of {KEY}")
    parser.add_argument("--from", dest="first", type=day, default=FIRST_DAY, help="first day, YYYY-MM-DD; else all")
    parser.add_argument("--to", dest="last", type=day, help="last day, else today")
    args = parser.parse_args()
    # What was interrupted yesterday goes on today.
    wanted = {"from": str(args.first), "to": str(args.last or "today")}
    args.last = args.last or datetime.date.today() + datetime.timedelta(days=1)  # the server may have it already
    if args.first > args.last:
        parser.error("the first day is after the last one")
    # Whatever is written is only for its owner.
    os.umask(0o077)
    server = Server(args.url, key_of(args.key_file))
    folder = prepared(args.folder)
    diary = Diary(folder, server.account(), {"url": server.url} | wanted)
    if diary.state["bytes"]:
        print("going on where it ended")
    start, after, missing = day(diary.state["from"]), diary.state["after"], 0
    seen = {after}
    while start <= args.last:
        end = min(start + datetime.timedelta(days=MOST_DAYS - 1), args.last)
        page = server.page(start, end, after)
        after = page.next
        if after is None:
            start = end + datetime.timedelta(days=1)
        elif after in seen:
            senseless("always the same page")
        seen.add(after)
        for entry in page.entries:
            photos = (entry["estimate"] or {}).get("photos", [])
            files = [diary.photo(server, photo) for photo in photos]
            missing += files.count(None)
            entry["photo_files"] = files
        diary.add(page.entries, str(start), after)
        if page.entries:
            print(f"  up to {page.entries[-1]['date']}")
    count = diary.finish()
    print(f"{count} entries in {folder / 'entries.json'}" + (f", {missing} photos are gone" if missing else ""))
    print("These are personal data: keep the folder out of any repository, and delete it when it is not needed.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit("\nInterrupted. Run it again, it goes on where it ended.")
    except OSError as error:
        sys.exit(f"The folder cannot be used: {printable(error)}")
