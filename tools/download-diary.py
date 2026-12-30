#!/usr/bin/env python3
"""Downloads the meals of a diary with their photos, to see where the estimates are wrong.

    export FOOD_READING_KEY=...       a key from Nastavení, Přístup ke čtení
    python3 tools/download-diary.py https://food.example.com ~/food-diary
    python3 tools/download-diary.py URL FOLDER --key-file key.txt --from 2026-03-01 --to 2026-03-31

The folder gets entries.json, a list as the server gives it (docs/api.md, "Reading
with a key"), and photos/. Each entry has also `photo_files`, where its photos are.
What was interrupted goes on where it ended when it is run again; photos that are
there already are not downloaded again, and entries.json is always a whole one.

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
from pathlib import Path

KEY = "FOOD_READING_KEY"
LOCAL = {"localhost", "127.0.0.1", "::1"}
# The server answers a year at once at most.
MOST_DAYS = 366
FIRST_DAY = datetime.date(2000, 1, 1)
TIMEOUT = 60
# The server allows so many requests in a minute; then it is asked again after a while.
PAUSE, TRIES = 15, 8
MOST_BYTES = 64 * 1024 * 1024


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """The key would go along."""

    def redirect_request(self, *_):
        return None


class Gone(Exception):
    """There is no such photo any more."""


class Server:
    def __init__(self, url: str, key: str):
        parts = urllib.parse.urlsplit(url)
        is_local = parts.hostname in LOCAL
        if parts.scheme != "https" and not (parts.scheme == "http" and is_local):
            sys.exit("The address must begin with https://, the key and the diary go there.")
        if not parts.hostname or parts.username or parts.password or parts.query or parts.fragment:
            sys.exit("Give only the address of the app, like https://food.example.com.")
        self.url = f"{parts.scheme}://{parts.netloc}{parts.path.rstrip('/')}"
        self._key = key
        # A proxy would read what goes to this computer without encryption.
        proxy = [urllib.request.ProxyHandler({})] if is_local else []
        self._opener = urllib.request.build_opener(NoRedirect, *proxy)

    def get(self, path: str) -> bytes:
        request = urllib.request.Request(f"{self.url}/api/read/{path}", headers={
            "Authorization": f"Bearer {self._key}", "User-Agent": "food download-diary.py"})
        for left in reversed(range(TRIES)):
            try:
                with self._opener.open(request, timeout=TIMEOUT) as answer:
                    data = answer.read(MOST_BYTES + 1)
                    if len(data) > MOST_BYTES:
                        sys.exit("The server sends more than a diary may have.")
                    return data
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
            except (OSError, http.client.HTTPException) as error:
                problem = str(error) or type(error).__name__
            if left:
                print(f"  {problem}, trying again in {PAUSE} s", file=sys.stderr)
                time.sleep(PAUSE)
        sys.exit(f"No answer ({problem}). Run it again later, it goes on where it ended.")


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
    if not folder.exists():
        folder.mkdir(mode=0o700)
    elif not folder.is_dir():
        sys.exit(f"{folder} is no folder.")
    elif folder.stat().st_mode & 0o077:
        sys.exit(f"Others can get into {folder}. Make it yours only: chmod 700, or choose a new folder.")
    elif any(folder.iterdir()) and not (folder / Diary.MARK).exists():
        sys.exit(f"There is something else in {folder}. Choose a new folder.")
    # Should somebody make a repository of it one day.
    (folder / ".gitignore").write_text("*\n")
    return folder


def replace(file: Path, data: bytes) -> None:
    """The file is a whole one at any time."""
    part = file.with_name(file.name + ".part")
    part.write_bytes(data)
    part.replace(file)


class Diary:
    """What is in the folder, and how far it is."""

    MARK = "progress.json"

    def __init__(self, folder: Path, wanted: dict):
        self.folder = folder
        self.progress = folder / self.MARK
        self.collected = folder / "entries.part.jsonl"
        self.photos = folder / "photos"
        self.photos.mkdir(mode=0o700, exist_ok=True)
        try:
            stored = json.loads(self.progress.read_text())
        except (OSError, ValueError):
            stored = {}
        if stored.get("wanted") == wanted and not stored.get("done") and self.collected.exists():
            self.state = stored
            # Of a page that was not written whole.
            os.truncate(self.collected, stored["bytes"])
        else:
            self.state = {"wanted": wanted, "done": False, "from": wanted["from"], "after": None, "bytes": 0}
            self.collected.write_bytes(b"")
            self._save()

    def _save(self) -> None:
        replace(self.progress, json.dumps(self.state).encode())

    def add(self, entries: list, start: str, after: str | None) -> None:
        """A page, and where the next one begins."""
        with open(self.collected, "ab") as file:
            for entry in entries:
                file.write(json.dumps(entry, ensure_ascii=False).encode() + b"\n")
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
        number, version = int(photo["id"]), str(photo["version"])
        if not re.fullmatch(r"[0-9A-Za-z]{1,64}", version):
            sys.exit("The server names a photo in a strange way.")
        for size in ("large", "small"):
            file = self.photos / f"{number}-{version}-{size}.jpg"
            # A large one from before is worth more than what the server has now.
            if not file.exists():
                if size == "large" and not photo["large"]:
                    continue
                try:
                    replace(file, server.get(f"photos/{number}/{size}/{version}"))
                except Gone:
                    continue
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
    diary = Diary(folder, {"url": server.url} | wanted)
    if diary.state["bytes"]:
        print("going on where it ended")
    start, after, missing = day(diary.state["from"]), diary.state["after"], 0
    while start <= args.last:
        end = min(start + datetime.timedelta(days=MOST_DAYS - 1), args.last)
        query = {"from": start, "to": end} | ({"after": after} if after else {})
        try:
            page = json.loads(server.get(f"entries?{urllib.parse.urlencode(query)}"))
            entries, after = page["entries"], page["next"]
        except (Gone, ValueError, KeyError, TypeError):
            sys.exit("This is no answer of the app. Is it its address, and does it have Přístup ke čtení in its settings?")
        for entry in entries:
            photos = (entry["estimate"] or {}).get("photos", [])
            files = [diary.photo(server, photo) for photo in photos]
            missing += files.count(None)
            entry["photo_files"] = files
        if after is None:
            start = end + datetime.timedelta(days=1)
        diary.add(entries, str(start), after)
        if entries:
            print(f"  up to {entries[-1]['date']}")
    count = diary.finish()
    print(f"{count} entries in {folder / 'entries.json'}" + (f", {missing} photos are gone" if missing else ""))
    print("These are personal data: keep the folder out of any repository, and delete it when it is not needed.")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        sys.exit("\nInterrupted. Run it again, it goes on where it ended.")
