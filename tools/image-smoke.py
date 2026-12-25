#!/usr/bin/env python3
"""Smoke test of the food image: python3 tools/image-smoke.py <image> [--port N]

Runs the locally built image as Compose does (read-only root, no capabilities,
no-new-privileges, the limits of deploy/docker-compose.example.yml, only /data
writable) over data directories that belong to different users: a fresh volume,
one of the image's user, one writable only through the group, one of another
user given by --user, and one that is not writable. Checks non-root, health,
login, database writes, the backup of the README during the first run, that the
data survives a restart and a new container, that nothing foreign in the
directory changes, and that a directory without rights ends in a clear message.
Works with Docker and Podman; removes what it creates. Standard library only.
"""

from __future__ import annotations

import argparse
import json
import re
import secrets
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
IMAGE_USER = "3103:3103"
OTHER_USER = "3105:3105"
HOST = "food.example.com"
PREFIX = f"food-smoke-{secrets.token_hex(3)}"
HARDENING = ["--read-only", "--cap-drop", "ALL", "--security-opt", "no-new-privileges"]
FOREIGN = "/data/foreign.txt"
SQLITE_IMAGE = f"localhost/{PREFIX}-sqlite3"
# Never through a proxy of the environment.
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))


class Failed(Exception):
    pass


def docker(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    result = subprocess.run(["docker", *args], capture_output=True, text=True, timeout=600)
    if check and result.returncode != 0:
        raise Failed(f"docker {' '.join(args[:2])}: {(result.stderr + result.stdout).strip()[-500:]}")
    return result


def expect(condition: bool, message: str, detail: object = "") -> None:
    if not condition:
        raise Failed(f"{message}: {detail}")
    print(f"ok: {message}", flush=True)


def limits() -> list[str]:
    """Those of the example stack, so that both are always the same."""
    example = (ROOT / "deploy/docker-compose.example.yml").read_text()
    names = {"mem_limit": "--memory", "memswap_limit": "--memory-swap", "pids_limit": "--pids-limit"}
    found = dict(re.findall(r"^ +(mem_limit|memswap_limit|pids_limit): (\S+)$", example, re.M))
    if found.keys() != names.keys():
        raise Failed(f"the example stack has only the limits {found}")
    return [word for name, value in found.items() for word in (names[name], value)]


def build_image() -> str:
    """The pinned image of the build stage: it has a shell for preparing and
    looking at data directories."""
    return re.search(r"^FROM (\S+) AS build", (ROOT / "Dockerfile").read_text(), re.M)[1]


def as_root(volume: str, script: str) -> str:
    return docker("run", "--rm", "--network", "none", "--user", "0:0", "-v", f"{volume}:/data", build_image(),
                  "sh", "-ec", script).stdout


def backup_command() -> str:
    """The backup of a running app exactly as the README says it."""
    commands = re.findall(r"^sudo (sh -c .*VACUUM INTO.*)$", (ROOT / "README.md").read_text(), re.M)
    if len(commands) != 1:
        raise Failed(f"the README has {len(commands)} backups with sqlite3")
    return commands[0]


def with_sqlite3(volume: str, script: str) -> str:
    """Runs a script as root on a server with sqlite3, with its paths."""
    return docker("run", "--rm", "--pull=never", "--network", "none", "-v", f"{volume}:/srv/food",
                  "-v", f"{volume}-backup:/zaloha", SQLITE_IMAGE, "sh", "-ec", script).stdout


class App:
    def __init__(self, port: int) -> None:
        self.base = f"http://127.0.0.1:{port}"
        self.cookie = ""

    def call(self, method: str, path: str, body: object = None) -> tuple[int, str, bytes]:
        """Status, the session cookie and body."""
        headers = {"Host": HOST, "Content-Type": "application/json", "Cookie": self.cookie}
        data = None if body is None else json.dumps(body).encode()
        request = urllib.request.Request(self.base + path, data=data, method=method, headers=headers)
        try:
            with OPENER.open(request, timeout=10) as response:
                cookies = [c.split(";")[0] for c in response.headers.get_all("Set-Cookie", [])]
                session = next((c for c in cookies if c.startswith("__Host-food_session=")), "")
                return response.status, session, response.read()
        except urllib.error.HTTPError as error:
            return error.code, "", error.read()

    def wait(self) -> None:
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            try:
                if self.call("GET", "/healthz")[0] == 200:
                    return
            except OSError:
                pass
            time.sleep(0.3)
        raise Failed("the app did not become healthy")

    def save(self, title: str) -> None:
        item = {"name": title, "grams": 300, "kcal": 150, "protein": 6, "carbs": 15, "fat": 7}
        entry = {"key": secrets.token_hex(16), "date": "2026-03-01", "time": "12:00", "items": [item]}
        status, _, body = self.call("POST", "/api/entries", entry)
        if status != 200:
            raise Failed(f"POST /api/entries: {status} {body[:200]!r}")

    def titles(self) -> list[str]:
        status, _, body = self.call("GET", "/api/days/2026-03-01")
        if status != 200:
            raise Failed(f"GET /api/days: {status} {body[:200]!r}")
        return [entry["title"] for entry in json.loads(body)["entries"]]


def process_uids(name: str) -> set[str]:
    podman = "podman" in docker("version").stdout.lower()
    listing = docker("top", name, "pid", "uid") if podman else docker("top", name, "-eo", "pid,uid")
    return {line.split()[1] for line in listing.stdout.splitlines()[1:] if line.split()}


def check_image(image: str) -> None:
    inspected = json.loads(docker("image", "inspect", image).stdout)[0]
    config = inspected["Config"]
    expect(config.get("User") == IMAGE_USER, f"the image user is {IMAGE_USER}", config.get("User"))
    expect("/data" in (config.get("Volumes") or {}), "/data is a volume", config.get("Volumes"))
    # Docker keeps it in the configuration, Podman beside it.
    healthcheck = (config.get("Healthcheck") or inspected.get("Healthcheck") or {}).get("Test")
    expect(healthcheck == ["CMD", "/food", "healthcheck"], "the image has its healthcheck", healthcheck)
    shell = docker("run", "--rm", "--pull=never", "--entrypoint", "/bin/sh", image, "-c", "true", check=False)
    expect(shell.returncode != 0, "there is no shell in the image")


def check_unwritable(image: str) -> None:
    volume = f"{PREFIX}-closed"
    # Not `ls -la`: its line `..` is about the helper container, a new one each time.
    look = "find /data -exec stat -c '%A %u:%g %s %y %n' {} +"
    docker("volume", "create", volume)
    try:
        for state, script in {
            "a directory of root": f"touch {FOREIGN}; chown 0:0 /data; chmod 755 /data",
            "a database of another user": "touch /data/food.sqlite; chmod 600 /data/food.sqlite; chmod 777 /data",
        }.items():
            as_root(volume, script)
            before = as_root(volume, look)
            refused = docker("run", "--rm", "--pull=never", *HARDENING, "--network", "none", "-v", f"{volume}:/data",
                             image, check=False)
            log = refused.stdout + refused.stderr
            expect(refused.returncode != 0, f"[{state}] the app ends with an error", refused.returncode)
            expect("/data/food.sqlite" in log and "uid 3103 (gid 3103) must be able to write" in log,
                   f"[{state}] the log names the path and the uid", log)
            after = as_root(volume, look)
            expect(after == before, f"[{state}] nothing changed", f"before\n{before}after\n{after}")
    finally:
        docker("volume", "rm", "-f", volume, check=False)


def check_data(image: str, port: int, name: str, user: str | None, prepare: str | None) -> None:
    """One data directory through two containers. `user` None is the image's
    own, `prepare` None a fresh volume."""
    container = f"{PREFIX}-{name}"
    uid = (user or IMAGE_USER).split(":")[0]
    password = f"test-{secrets.token_hex(12)}"
    key = f"sk-test-{secrets.token_hex(12)}"
    run = ["run", "-d", "--pull=never", "--name", container, *HARDENING, *limits(), "-p", f"127.0.0.1:{port}:8080",
           "-v", f"{container}:/data", "-e", f"FOOD_ANTHROPIC_API_KEY={key}", "-e", f"FOOD_PUBLIC_HOST={HOST}"]
    if user:
        run += ["--user", user]
    docker("volume", "create", container)
    docker("volume", "create", f"{container}-backup")
    look = f"stat -c '%u:%g %a %n' /data; stat -c '%u:%g %a %s %Y %n' {FOREIGN}"
    try:
        if prepare:
            # The foreign file also keeps the engine from giving an empty
            # volume to the image's user.
            as_root(container, f"echo foreign > {FOREIGN}; chmod 600 {FOREIGN}; {prepare}")
            before = as_root(container, look)
        docker(*run, image)
        app = App(port)
        app.wait()
        expect(process_uids(container) == {uid}, f"[{name}] runs as {uid}", process_uids(container))
        health = docker("exec", container, "/food", "healthcheck", check=False)
        expect(health.returncode == 0, f"[{name}] the healthcheck command passes", health.stderr)
        status = app.call("GET", "/api/foods")[0]
        expect(status == 401, f"[{name}] the API needs a login", status)
        logs = docker("logs", container)
        code = re.search(r"administrator: (\w+)", logs.stdout + logs.stderr)
        expect(code is not None, f"[{name}] the log has the code for the first login")
        account = {"name": "sprava", "password": password}
        status = app.call("POST", "/api/setup", {"code": "wrong", **account})[0]
        expect(400 <= status < 500, f"[{name}] a wrong code is refused", status)
        status, cookie, body = app.call("POST", "/api/setup", {"code": code[1], **account})
        expect(status == 204 and cookie != "", f"[{name}] the first account is made", (status, body))
        app.cookie = cookie
        app.save("before the backup")
        expect(app.titles() == ["before the backup"], f"[{name}] an entry is saved")
        with_sqlite3(container, backup_command())
        files = with_sqlite3(container, "ls /srv/food").split()
        app.save("after the backup")
        saved = ["before the backup", "after the backup"]

        docker("restart", container)
        app.wait()
        expect(app.titles() == saved, f"[{name}] data and login survive a backup in the first run and a restart",
               app.titles())
        expect("food.sqlite-wal" in files, f"[{name}] the backup left the write-ahead log alone", files)
        mode = with_sqlite3(container, "stat -c %a /zaloha/*").split()
        expect(mode == ["600"], f"[{name}] only its owner can read the backup", mode)
        backup = with_sqlite3(container, "sqlite3 /zaloha/food-*.sqlite 'PRAGMA integrity_check; SELECT title FROM entry'")
        expect(backup.split("\n") == ["ok", "before the backup", ""], f"[{name}] the backup opens", backup)
        docker("rm", "-f", container)
        docker(*run, image)
        app.wait()
        expect(app.titles() == saved, f"[{name}] data survives a new container", app.titles())
        reset = docker("exec", container, "/food", "reset-password", "sprava", check=False)
        fresh = re.search(r"Nové heslo: (\S+)", reset.stdout)
        expect(fresh is not None, f"[{name}] reset-password prints a new password", reset.stderr)
        app.cookie = ""
        status = app.call("POST", "/api/login", {"name": "sprava", "password": fresh[1]})[0]
        expect(status == 204, f"[{name}] and it works", status)
        logs = docker("logs", container)
        expect(all(secret not in logs.stdout + logs.stderr for secret in (password, key, fresh[1])),
               f"[{name}] no secret is in the log")

        files = as_root(container, "stat -c '%u %a %n' /data/food.sqlite*").splitlines()
        expect(len(files) > 0 and all(line.startswith(f"{uid} 600 ") for line in files),
               f"[{name}] the database is private", files)
        if prepare:
            after = as_root(container, look)
            expect(after == before, f"[{name}] the directory and a foreign file are as before", (before, after))
    except Failed:
        logs = docker("logs", "--tail", "30", container, check=False)
        print(logs.stdout + logs.stderr)
        raise
    finally:
        docker("rm", "-f", container, check=False)
        docker("volume", "rm", "-f", container, f"{container}-backup", check=False)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("image")
    parser.add_argument("--port", type=int, default=8092, help="host port on 127.0.0.1 (default: %(default)s)")
    args = parser.parse_args()
    try:
        check_image(args.image)
        docker("build", "--target", "sqlite3", "-t", SQLITE_IMAGE, str(ROOT))
        check_unwritable(args.image)
        for name, user, prepare in (
            ("fresh", None, None),
            ("owner", None, f"chown {IMAGE_USER} /data; chmod 700 /data"),
            ("group", None, "chown 0:3103 /data; chmod 2770 /data"),
            ("other-user", OTHER_USER, f"chown {OTHER_USER} /data; chmod 700 /data"),
        ):
            check_data(args.image, args.port, name, user, prepare)
    except Failed as error:
        print(f"FAIL: {error}")
        return 1
    finally:
        docker("rmi", "-f", SQLITE_IMAGE, check=False)
    print("image smoke test passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
