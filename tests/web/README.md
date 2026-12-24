# Browser suites

They test the app in WebKit (what an iPhone has) and Chromium with
[Playwright](https://playwright.dev). The app itself needs no Node.js; it is
used only here.

```sh
cargo build
npm ci --ignore-scripts --prefix tests/web
(cd tests/web && npx playwright-core install webkit chromium)   # once for each version

node tests/web/run.mjs                      # everything in both browsers, 3 suites at once
node tests/web/run.mjs --changed main       # only what the changes since main need
node tests/web/run.mjs --browser webkit --only scanner --verbose
node tests/web/run.mjs --only troubles --test "quick taps"
node tests/web/run.mjs --help
```

The end says what failed and where its log and screenshot are (`output/`); the
exit code is 0 only when nothing did.

## How it works

- Every suite is a program of its own (`suites/`). It starts its own app with an
  empty database, a fake Claude and fake Open Food Facts (`tools/fake-*.py`), all
  on ports that the system gives it, so any number can run at once.
- Between the browser and the app there is a network that loses, holds and
  delays what a test asks for (`lib/network.mjs`). `api()` goes past it.
- It is always early afternoon: a suite runs in a time zone in which it is now
  between 12:30 and 13:30, so that it ends before lunch does, at 14:00. What a test
  writes for today at a fixed time is at 12:30 at the latest, else it may be in the
  future. `--hour 23` tries another hour; not all suites make sense at all hours.
- `lib/world.mjs` has the words that the suites are written in. Something that
  two suites need belongs there or in another file of `lib/`.
- `suites.mjs` says what each suite is about and which subjects a changed file
  concerns. A file that it does not know needs everything.

## Writing a test

- Wait for a state (`waitFor`, `until`, `reads`, `settled`), not for a time. A
  `sleep` is only right where nothing may happen for that long.
- Look for a state that was not there before: a text that the screen already
  has, or that the test itself typed, waits for nothing.
- A test must pass on a busy machine: run it with `--jobs 6` a few times.
- Data and pictures are invented and drawn by the tests, never taken from life.

CI runs everything in both browsers on Linux, in the image of the same version of
Playwright: `package.json`, the lock file and the image in
`.github/workflows/ci.yml` change together (`tools/dep-age.py` checks it).
