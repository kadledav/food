#!/usr/bin/env python3
"""Fails if anything pinned in the repository was released less than --days
(default 5) ago, is not pinned, or cannot be dated.

Checked: crates of Cargo.lock and npm packages of tests/web/package-lock.json
(transitive ones included), the Rust release of rust-toolchain.toml, `FROM` and
`COPY --from` images, apt packages and the Debian snapshot of the Dockerfile,
and in .github/workflows every `uses:` (commit SHA with its tag), `runs-on:`,
`image:` and `container:`; `image:` lines of deploy/*.yml.

In `run:` steps and the Dockerfile it also recognizes the usual ways to install
something (cargo, pip, npm, docker, podman, apt, curl and a few more), by simple
patterns, not by understanding the shell: exact versions of cargo, pip and npm
packages are dated without their own dependencies, the rest is only reported.
A script, a variable or an unusual command can hide a dependency from it, so it
catches accidents and does not replace reading a change. Set GITHUB_TOKEN to
raise the GitHub API rate limit.
Standard library only.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import sys
import time
import tomllib
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
# Built from this repository, so not a third-party dependency.
OWN_IMAGE = "ghcr.io/kadledav/food"
ARCHES = ("amd64", "arm64")
IMAGE_REF = re.compile(r"(?P<name>[a-z0-9./_-]+):(?P<tag>[A-Za-z0-9_.-]+)@(?P<digest>sha256:[0-9a-f]{64})")
USES = re.compile(
    r"^\s*(?:-\s+)?uses:\s+(?:(?P<local>\./\S+)|(?P<repo>[\w.-]+/[\w.-]+)(?:/[\w./-]+)?@(?P<sha>[0-9a-f]{40})"
    r"\s+#\s+(?P<tag>v\d+\.\d+\.\d+))\s*$"
)
APT_PIN = re.compile(r"^(?P<package>[a-z0-9][a-z0-9+.-]+)=(?P<version>[0-9A-Za-z.+~:-]+)$")
SNAPSHOT = re.compile(r"https://snapshot\.debian\.org/archive/debian/(\d{8}T\d{6}Z)")
MANIFEST_TYPES = ", ".join(
    f"application/vnd.{kind}+json"
    for kind in ("oci.image.index.v1", "docker.distribution.manifest.list.v2",
                 "oci.image.manifest.v1", "docker.distribution.manifest.v2")
)


class Unknown(Exception):
    """A release that cannot be dated; the check fails."""


def fetch(url: str, headers: dict[str, str] | None = None) -> bytes:
    headers = {"User-Agent": "dep-age-check/1.0", **(headers or {})}
    for attempt in range(4):
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as response:
                return response.read()
        except urllib.error.HTTPError as error:
            if error.code not in (429, 500, 502, 503, 504) or attempt == 3:
                raise
        except (urllib.error.URLError, TimeoutError):
            if attempt == 3:
                raise
        time.sleep(2 ** (attempt + 1))
    raise Unknown(url)


def timestamp(text: str) -> dt.datetime:
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def end_of_day(day: str) -> dt.datetime:
    return dt.datetime.combine(dt.date.fromisoformat(day), dt.time.max, dt.timezone.utc)


def crate_date(name: str, version: str) -> dt.datetime:
    time.sleep(1)  # crates.io asks for at most one request per second
    return timestamp(json.loads(fetch(f"https://crates.io/api/v1/crates/{name}/{version}"))["version"]["created_at"])


def pypi_date(name: str, version: str) -> dt.datetime:
    files = json.loads(fetch(f"https://pypi.org/pypi/{name}/{version}/json"))["urls"]
    if not files:
        raise Unknown("no files in the release")
    return max(timestamp(f["upload_time_iso_8601"]) for f in files)


def npm_date(name: str, version: str) -> dt.datetime:
    quoted = urllib.parse.quote(name, safe="@")
    return timestamp(json.loads(fetch(f"https://registry.npmjs.org/{quoted}"))["time"][version])


def rust_date(version: str) -> dt.datetime:
    manifest = fetch(f"https://static.rust-lang.org/dist/channel-rust-{version}.toml").decode()
    return end_of_day(tomllib.loads(manifest)["date"])


def github(path: str) -> dict:
    headers = {"Accept": "application/vnd.github+json"}
    if token := os.environ.get("GITHUB_TOKEN"):
        headers["Authorization"] = f"Bearer {token}"
    return json.loads(fetch(f"https://api.github.com{path}", headers))


def action_date(repo: str, sha: str, tag: str) -> dt.datetime:
    """The latest of commit, tag and release date; the tag must name the SHA."""
    target = github(f"/repos/{repo}/git/ref/tags/{tag}")["object"]
    dates = []
    if target["type"] == "tag":
        annotated = github(f"/repos/{repo}/git/tags/{target['sha']}")
        dates.append(timestamp(annotated["tagger"]["date"]))
        target = annotated["object"]
    if target["sha"] != sha:
        raise Unknown(f"tag {tag} is {target['sha']}, not the pinned {sha}")
    dates.append(timestamp(github(f"/repos/{repo}/commits/{sha}")["commit"]["committer"]["date"]))
    try:
        dates.append(timestamp(github(f"/repos/{repo}/releases/tags/{tag}")["published_at"]))
    except urllib.error.HTTPError as error:
        if error.code != 404:
            raise
    return max(dates)


def image_date(name: str, digest: str) -> dt.datetime:
    """gcr.io's upload time; elsewhere the newest `created` of the configs."""
    first, _, rest = name.partition("/")
    if first == "gcr.io":
        info = json.loads(fetch(f"https://gcr.io/v2/{rest}/tags/list"))["manifest"][digest]
        return dt.datetime.fromtimestamp(int(info["timeUploadedMs"]) / 1000, dt.timezone.utc)
    headers = {"Accept": MANIFEST_TYPES, "User-Agent": "dep-age-check/1.0"}
    if first == "mcr.microsoft.com":  # asks for no token
        registry, repo = f"https://{first}", rest
    elif "." in first:
        raise Unknown(f"registry {first} is not supported")
    else:
        registry, repo = "https://registry-1.docker.io", name if "/" in name else f"library/{name}"
        token = json.loads(fetch(
            f"https://auth.docker.io/token?service=registry.docker.io&scope=repository:{repo}:pull"))["token"]
        headers["Authorization"] = f"Bearer {token}"

    def get(path: str) -> dict:
        class NoForward(urllib.request.HTTPRedirectHandler):
            # Blob storage rejects requests that carry the registry token.
            def redirect_request(self, req, fp, code, msg, headers, newurl):
                return urllib.request.Request(newurl, headers={"User-Agent": "dep-age-check/1.0"})

        request = urllib.request.Request(f"{registry}/v2/{repo}/{path}", headers=headers)
        with urllib.request.build_opener(NoForward).open(request, timeout=60) as response:
            return json.loads(response.read())

    top = get(f"manifests/{digest}")
    manifests = [
        get(f"manifests/{m['digest']}") for m in top.get("manifests", [])
        if m.get("platform", {}).get("os") not in (None, "unknown")
    ] or [top]
    created = max(timestamp(get(f"blobs/{m['config']['digest']}")["created"]) for m in manifests)
    if created.year < 2015:
        raise Unknown("the image has no real creation date")
    return created


def debian_date(package: str, version: str) -> dt.datetime:
    """When the package first was in the archive, for the later architecture."""
    data = json.loads(fetch(
        f"https://snapshot.debian.org/mr/binary/{urllib.parse.quote(package)}/"
        f"{urllib.parse.quote(version)}/binfiles?fileinfo=1"))
    dates = []
    for arch in ARCHES:
        seen = [
            info["first_seen"]
            for item in data["result"] if item["architecture"] in (arch, "all")
            for info in data["fileinfo"][item["hash"]] if info["archive_name"] in ("debian", "debian-security")
        ]
        if not seen:
            raise Unknown(f"not in the Debian archive for {arch}")
        dates.append(timestamp(min(seen)))
    return max(dates)


EXACT = r"\d+\.\d+\.\d+[\w.+-]*"
CARGO_TOOL = re.compile(rf"(?P<name>[\w-]+)@(?P<version>{EXACT})")
PIP_TOOL = re.compile(r"(?P<name>[\w.-]+)(?:\[[\w,-]+\])?==(?P<version>\d[\w.+!-]*)")
NPM_TOOL = re.compile(rf"(?P<name>(?:@[\w.-]+/)?[\w.-]+)@(?P<version>{EXACT})")
SEPARATOR = re.compile(r"&&|\|\||[;|\n(){}]")
# Commands that change what is installed, or run something fetched just now.
UNDATED = re.compile(
    r"^(?:(?:curl|wget)\s.*https?://|(?:go|gem|brew|snap) install\b"
    r"|(?:apk|dnf|yum) (?:add|install)\b|(?:uvx|pipx|bunx|deno)\s)"
)


def installed(script: str, where: str, pins: dict[str, object], problems: list[str], image) -> None:
    """Adds what the commands of a shell script install, apt aside."""
    for command in SEPARATOR.split(script.replace("\\\n", " ")):
        words = [w.strip("\"'") for w in command.split()]
        while words and (words[0] in ("sudo", "RUN", "then", "do", "else", "exec", "time", "if", "!", "-")
                         or re.match(r"^\w+=", words[0])):
            words.pop(0)
        line = " ".join(words)
        rest: list[str] = []
        if re.match(r"^cargo (binstall|install)\b", line):
            pattern, lookup, kind, rest = CARGO_TOOL, crate_date, "cargo tool", words[2:]
            # `name --version X` says the same as `name@X`.
            joined = re.sub(r"(?:^| )--(?:version|vers)[ =]=?(\S+)", r" \1", " ".join(rest)).split()
            if len(names := [w for w in joined if not w.startswith("-")]) == 2 and "@" not in names[0]:
                rest = [f"{names[0]}@{names[1]}"]
        elif match := re.match(r"^(?:python3? -m )?pip3? install\b", line):
            pattern, lookup, kind, rest = PIP_TOOL, pypi_date, "pip package", line[match.end():].split()
        elif match := re.match(r"^(?:npm (?:install|i|add|exec)|npx)\b", line):
            pattern, lookup, kind, rest = NPM_TOOL, npm_date, "npm package", line[match.end():].split()
            if line.startswith(("npx", "npm exec")):  # what follows are arguments of the tool
                rest = [w for w in rest if not w.startswith("-")][:1]
        elif re.match(r"^(?:docker|podman) (?:run|pull|create)\b", line):
            if not IMAGE_REF.search(line):
                problems.append(f"{where}: `{line[:60]}` has no image pinned by tag and digest")
            for match in IMAGE_REF.finditer(line):
                image(match)
            continue
        elif match := re.match(r"^rustup (?:toolchain install|default|update)\b", line):
            # Targets and components belong to the release that is checked.
            if [w for w in line[match.end():].split() if not w.startswith("-")]:
                problems.append(f"{where}: `{line[:60]}` must follow rust-toolchain.toml")
            continue
        elif UNDATED.match(line):
            problems.append(f"{where}: `{line[:60]}` installs something that cannot be dated")
            continue
        else:
            continue
        tools = [w for w in rest if not w.startswith("-")]
        if not tools:
            problems.append(f"{where}: `{line[:60]}` does not say what it installs")
        for tool in tools:
            if match := pattern.fullmatch(tool):
                name, version = match["name"], match["version"]
                pins[f"{kind} {name} {version}"] = lambda f=lookup, n=name, v=version: f(n, v)
            else:
                problems.append(f"{where}: {kind} {tool} has no exact version")


def run_steps(text: str) -> list[tuple[int, str]]:
    """The scripts of `run:` in a workflow with their line numbers."""
    lines = text.splitlines()
    steps = []
    for number, line in enumerate(lines, 1):
        match = re.match(r"^(\s*(?:-\s+)?)run:\s*(.*)$", line)
        if not match:
            continue
        script = [] if match[2][:1] in ("|", ">") else [match[2]]
        for following in lines[number:]:
            if following.strip() and len(following) - len(following.lstrip()) <= len(match[1]):
                break
            if not following.lstrip().startswith("#"):
                script.append(following)
        steps.append((number, "\n".join(script)))
    return steps


def collect(problems: list[str]) -> dict[str, object]:
    """Every pin as {label: lookup of its date}."""
    pins: dict[str, object] = {}

    def image(match: re.Match) -> None:
        name, tag, digest = match["name"], match["tag"], match["digest"]
        pins[f"image {name}:{tag}@{digest[:19]}"] = lambda: image_date(name, digest)

    for package in tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]:
        name, version, source = package["name"], package["version"], package.get("source")
        if source == CRATES_IO:
            pins[f"crate {name} {version}"] = lambda n=name, v=version: crate_date(n, v)
        elif source is not None or name != "food":
            problems.append(f"Cargo.lock: {name} {version} does not come from crates.io")

    lock = json.loads((ROOT / "tests" / "web" / "package-lock.json").read_text())
    for path, package in lock["packages"].items():
        if not path:  # the folder itself
            continue
        name, version = path.rpartition("node_modules/")[2], package["version"]
        if package.get("resolved", "").startswith(f"https://registry.npmjs.org/{name}/-/"):
            pins[f"npm package {name} {version}"] = lambda n=name, v=version: npm_date(n, v)
        else:
            problems.append(f"package-lock.json: {name} {version} does not come from registry.npmjs.org")
    playwright = lock["packages"]["node_modules/playwright-core"]["version"]

    rust = tomllib.loads((ROOT / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    if re.fullmatch(r"\d+\.\d+\.\d+", rust):
        pins[f"Rust {rust}"] = lambda: rust_date(rust)
    else:
        problems.append(f"rust-toolchain.toml: channel {rust} is not an exact release")

    # Dockerfile (when there is one), with continued lines joined and comments dropped.
    dockerfile = ROOT / "Dockerfile"
    lines = dockerfile.read_text().splitlines() if dockerfile.is_file() else []
    text = "\n".join(l for l in lines if not l.lstrip().startswith("#"))
    text = text.replace("\\\n", " ")
    stages: set[str] = set()
    for line in text.splitlines():
        words = line.split()
        if words and words[0].upper() == "FROM":
            source = next(w for w in words[1:] if not w.startswith("--"))
            if match := IMAGE_REF.fullmatch(source):
                image(match)
                if match["name"] == "rust" and not match["tag"].startswith(f"{rust}-"):
                    problems.append(f"Dockerfile: {source} is not Rust {rust} of rust-toolchain.toml")
            elif source not in stages and source != "scratch":
                problems.append(f"Dockerfile: FROM {source} is not pinned by tag and digest")
            if len(words) >= 3 and words[-2].upper() == "AS":
                stages.add(words[-1])
        elif words and words[0].upper() in ("COPY", "ADD", "RUN"):
            for source in re.findall(r"--(?:from=|mount=\S*?\bfrom=)([^\s,]+)", line):
                if match := IMAGE_REF.fullmatch(source):
                    image(match)
                elif source not in stages and not source.isdigit():
                    problems.append(f"Dockerfile: --from={source} is not pinned by tag and digest")
            if words[0].upper() == "ADD" and "://" in line:
                problems.append(f"Dockerfile: `{line[:60]}` downloads something that cannot be dated")
            if words[0].upper() == "RUN":
                installed(line, "Dockerfile", pins, problems, image)
    for arguments in re.findall(r"apt-get install([^&|;)\"]*)", text):
        for word in arguments.split():
            if match := APT_PIN.match(word):
                package, version = match["package"], match["version"]
                pins[f"apt {package} {version}"] = lambda p=package, v=version: debian_date(p, v)
            elif not word.startswith("-"):
                problems.append(f"Dockerfile: apt package {word} has no exact version")
    snapshots = SNAPSHOT.findall(text)
    if "apt-get install" in text and not snapshots:
        problems.append("Dockerfile: apt must use a snapshot.debian.org archive")
    for stamp in snapshots:
        pins[f"Debian snapshot {stamp}"] = lambda s=stamp: dt.datetime.strptime(
            s, "%Y%m%dT%H%M%SZ").replace(tzinfo=dt.timezone.utc)

    for path in sorted((ROOT / ".github" / "workflows").glob("*.y*ml")):
        for number, script in run_steps(path.read_text()):
            where = f"{path.name}:{number}"
            installed(script, where, pins, problems, image)
            if re.search(r"\b(?:apt|apt-get) (?:-\S+ )*install\b", script):
                problems.append(f"{where}: apt packages of the runner cannot be pinned")
        for number, line in enumerate(path.read_text().splitlines(), 1):
            where = f"{path.name}:{number}"
            line = "" if line.lstrip().startswith("#") else line
            for match in IMAGE_REF.finditer(line):
                image(match)
                # Another image would not have the browsers that the package looks for.
                if match["name"] == "mcr.microsoft.com/playwright" and not match["tag"].startswith(f"v{playwright}-"):
                    problems.append(f"{where}: {match['tag']} is not Playwright {playwright} of package-lock.json")
            if match := re.match(r"\s*(?:-\s+)?(?:image|container):\s+[\"']?([^\s\"'#]+)", line):
                own = match[1].startswith((OWN_IMAGE, "${{"))
                if not own and not IMAGE_REF.fullmatch(match[1]):
                    problems.append(f"{where}: image {match[1]} is not pinned by tag and digest")
            if re.match(r"\s*(-\s+)?uses:", line):
                match = USES.match(line)
                if not match:
                    problems.append(f"{where}: pin the action as owner/repo@<commit SHA> # vX.Y.Z")
                elif not match["local"]:
                    repo, sha, tag = match["repo"], match["sha"], match["tag"]
                    pins[f"action {repo} {tag}"] = lambda r=repo, s=sha, t=tag: action_date(r, s, t)
            if re.search(r"runs-on:.*latest|runner:.*latest", line):
                problems.append(f"{where}: use a versioned runner label")

    for path in sorted((ROOT / "deploy").glob("*.y*ml")):
        for reference in re.findall(r"^\s*image:\s*(\S+)", path.read_text(), re.M):
            if reference.startswith(f"{OWN_IMAGE}:"):
                continue
            if match := IMAGE_REF.fullmatch(reference):
                image(match)
            else:
                problems.append(f"{path.name}: image {reference} is not pinned by tag and digest")
    return pins


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--days", type=int, default=5, help="minimal age of a release (default: %(default)s)")
    args = parser.parse_args()
    problems: list[str] = []
    pins = collect(problems)
    limit = dt.datetime.now(dt.timezone.utc) - dt.timedelta(days=args.days)
    for label, lookup in pins.items():
        try:
            published = lookup()
        except (Unknown, urllib.error.URLError, TimeoutError, KeyError, ValueError) as error:
            problems.append(f"{label}: cannot be dated: {error}")
            continue
        if published > limit:
            problems.append(f"{label}: released {published:%Y-%m-%d}, younger than {args.days} days")
        elif not label.startswith("crate "):
            print(f"ok: {label} ({published:%Y-%m-%d})")
    for problem in problems:
        print(f"FAIL: {problem}")
    print(f"dep-age: {len(pins)} pins checked, {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
