# API

JSON over HTTP, same origin only. Every path starts with `/api`. Texts for the
user (messages, reasons) are Czech, everything else is English.

- **Login** is an `HttpOnly` cookie, nothing to handle in scripts. `401` means
  logged out: go to the login page. With `FOOD_PUBLIC_HOST` it is `__Host-food_session`, which no
  other host can set; without it, over plain HTTP, `food_session`. Only `/quick` has a key instead,
  see "Shortcuts of an iPhone".
- **`Food-User: ID`**, an optional header: the user the page belongs to. When somebody else is
  logged in meanwhile, the answer is `401` with `"code": "other_user"` next to `message`, before
  the body is read, and nothing is done. A `401` without `code` is an expired login. Only
  `GET /session`, `POST /login`, `POST /setup` and what is under them do not look at it.
- **Errors** have a status and `{ "message": "Czech sentence" }` to show as it is:
  `401` logged out, `403` administrators only, `404` not there (also for things of
  others), `409` the page is stale or the thing exists (reload, show the message),
  `422` refused input, `429` too many attempts, uploads or large answers at once, `500` failure, `507` no space on the disk of the server (nothing was written, try it later). Without this JSON
  come: `429`, `502` and others from a proxy in front of the server, `400` with plain text for addresses that do not parse (`/entries/x`, a
  wrong date), an empty `404` for a path that is no part of the API. So read the
  message only when there is one, and have a general sentence for the rest. Requests of shortcuts
  under `/quick` are refused with `200`, see there.
- **Large answers**, over 64 kB (an export, a report, a day of an older version): a user gets one at a
  time and all users together two, the next one waits for up to 15 s and then gets `429`. A reader who
  takes nothing for 40 s, or for 5 s while somebody waits, loses the connection. Photos do not count.
- **Writes** with an `Origin` that is not this very host get an empty `403`. With `FOOD_PUBLIC_HOST` it
  must be `https`, without it plain `http` is fine too.
- **Content Security Policy**: a page connects only to this host and plays a video only from it. `blob:` is allowed besides, for what the
  page itself has made: WebKit was once seen to refuse such an address while photos were sent.
- **Caches**: everything has `Cache-Control: private, no-store`, only photos may be kept
  (`private, max-age=2592000, immutable`, their address changes with them).
- **JSON bodies** need `Content-Type: application/json`, otherwise `422`.
- **`revision`** comes with everything that can be edited. Send the one the page
  showed; `409` when it changed meanwhile, before the values are looked at. The answer has the
  new state.
- **`key`** makes creating safe to repeat: a random UUID made once for each thing
  the user does and used again when the request is repeated. A repetition
  returns what the first request made, `409` when that was deleted since. All keys of a user
  are in one space and are kept for 60 days. `DELETE /keys/{key}` takes a request back, see
  "Undo by key".
- Dates are `YYYY-MM-DD`, times `HH:MM` in the time zone of the server. Times are compared as the
  clock shows them, so in the night when summer time begins or ends hours between two of them (a
  meal and a trouble) are one more or one less than they really were.
- `204` has no body.

## Accounts

| Request | Body | Answer |
|---|---|---|
| `GET /session` | | see below, works logged out |
| `POST /setup` | `{code, name, password}` | `204`, logged in as the first administrator; the code is in the log of the app |
| `POST /login` | `{name, password, code?}` | `204`; see [the second step](#the-second-step-of-logging-in) |
| `POST /logout` | | `204` |
| `POST /logout/others` | `{keys?}` | `204`, all other devices of the account are logged out. Its keys for shortcuts and for reading stay unless `keys` is true, so ask when there are any |
| `PUT /password` | `{old, new, unlink_google?, code?}` | `204`, other devices are logged out and keys for shortcuts and for reading deleted. Google stays unless `unlink_google` is true, so show whose it is. Taking it away needs the `code` of the second step when that is on, as `/google/unlink` does |
| `GET /users` ᴬ | | `[Account]`, each also with `google`: `{email, used, since, ends}` or `null`, see [below](#logging-in-by-google), and an administrator with `second_step`: is it on |
| `POST /users` ᴬ | `{name, password, role, proof?}` | `Account`; an administrator needs `proof` |
| `PUT /users/{id}` ᴬ | `{revision, role, blocked, proof?}` | `Account`; `422` for the last active administrator; `proof` is needed for every change of a role, and for blocking and unblocking an administrator, the own account included |
| `PUT /users/{id}/daily-analyses` ᴬ | `{revision, limit}` | `Account`; `limit` is 0 to 200 or `null` for the default, it must be there. Valid at once, also for today: with 0 also what still waits is not sent and fails with `not_allowed`; a lower limit above 0 lets run what was accepted. No `proof` |
| `GET /users/{id}/models` ᴬ | | `{revision, setting, lost, usual, precise, models, efforts}`, see "Which model answers" |
| `PUT /users/{id}/models` ᴬ | `{revision, setting}` | `Account`. Valid from the next request that is sent. `422` for a model or an effort that is not offered. No `proof` |
| `PUT /users/{id}/password` ᴬ | `{password, proof}` | `204`, the account is logged out, its second step turned off and its Google taken away; `422` for the own one, which needs the old password (`PUT /password`) |

ᴬ administrators only. Names have 1 to 40 characters, new passwords 12 to 200. `422` also for one of the
common passwords and for the name itself, whatever the case, accents, spaces and digits around. Say the
rule at the field. Older passwords of 8 characters go on working, and a login never says that one is weak.
`proof` = `{password, code?}` of who does it, so that a phone left open is not enough: the own password and,
with the own second step on, a code. `422` with `"code": "proof_needed"` when it is missing, with
`code_needed` or `wrong_code` as at the login, without `code` when the password is wrong. When the request
fails for something else, the code is not used up.
`Account` = `{id, revision, name, role: "admin" | "user", blocked, daily_analyses}`; `daily_analyses` is the own
daily limit of the account, `null` when the default holds.

`GET /session` is the first request of the page:

```json
{ "state": "setup" }
{ "state": "login" }
{ "state": "in", "user": { "id": 1, "revision": 1, "name": "eva", "role": "admin", "blocked": false,
  "daily_analyses": null }, "today": "2026-03-01", "analyses": { "available": true, "limit": 30, "spent": 4,
  "thorough": { "meal": "model", "label": "model", "dishes": "model", "recipe": "model" },
  "costs": { "meal": 600, "label": 600, "dishes": 600, "recipe": 600, "precise": 11000 } },
  "product_search": true, "help_video": null }
```

`available: false`: the server has no key, hide everything that asks the model. `limit` is the one of this
account. `0`: an administrator lets it ask nothing; keep the ways that need no model and say so at the others.
`thorough`: those of `meal`, `label`, `dishes` and `recipe` for which `precise: true` means more, each with how: `model`,
a stronger model answers, or `effort`, the same one with more effort. Promise a more thorough answer only there.
`costs`: what a photo of a usual meal is expected to cost this account for each kind of work and with
`precise: true`, in millionths of a dollar, `null` when it is not known. Which model it is, is not told.
`product_search: false`: Open Food Facts is switched off, say nothing about it and do not offer to look for
[products by name](#products-by-name). `help_video`: `{bytes, photos: {name, url, licence,
licence_url}}`, how large the video of the help is and whose photos are in it, `null` when this version has
none, see "The video of the help".

Where people may log in by Google there is also `"google": "also"`, or `"only"` where passwords are not
used; without it do not offer it. `"stuck": true` next to `"state": "login"`: only by Google, but no
administrator has logged in by it yet.

### Use and price of the model

| Request | Answer |
|---|---|
| `GET /usage` | `{since, spent, limit, preset, weeks, months}`: the own use; `spent` of today's `limit`; `preset` is only the name of what an administrator chose, `cheapest`, `cheap` or `own` |
| `GET /activity` ᴬ | `{since, accounts: [{id, used_on, preset, lost_models, week}], database: {bytes, photos}}` |
| `GET /activity/{id}` ᴬ | `{since, default_limit, most_limit, weeks, months}` of one account, and what holds without an own limit and the highest one |

A week goes from Monday to Sunday, in the time zone of the app; each week and month is

```json
{ "from": "2026-12-21", "to": "2026-12-27", "days": 5, "meals": 17,
  "requests": 21, "unusable": 1, "failed": 2, "cost": 21400, "unpriced": 0 }
```

- `weeks` and `months` begin with the present one, which is always there, and end with the oldest that has
  something in it: at most 26 weeks and 25 months.
- `days` and `meals`: with an entry, and all entries, up to today. They are counted from the diary, so they go back
  before `since` and change with it.
- `requests`: calls of the model that are over. Of them `unusable` had an answer that was of no use and was paid,
  `failed` had none and nobody knows of any price. They stay whatever happens with the meal. Each is written down
  when it is sent, so one that a restart cut off counts as failed, also when its meal is gone.
- `cost` is in millionths of a dollar, a whole number, by the prices of that day in `src/price.rs`. It is an
  estimate, the Claude Console has the exact amount. `unpriced`: so many answers came from a model without a known
  price, then `cost` is "at least".
- `since`: the day from which `requests`, `cost` and `used_on` are known. `used_on` is the last day when the account
  was used, `null` when not since then.
- The sizes are in bytes, `photos` is a part of `bytes`.
- An administrator gets nothing else about others: no titles, notes, photos, weights or times.

### Which model answers

`setting` is `{"preset": "cheapest"}` (the usual model for everything), `{"preset": "cheap"}` (the default: the usual
one, and the precise one for `precise: true`) or an own choice, always whole:

```json
{ "preset": "own",
  "meal": { "model": "claude-haiku-5-5", "effort": "medium" }, "label": {}, "dishes": {}, "recipe": {},
  "precise": { "model": "claude-sonnet-5-6", "effort": "low" } }
```

(each of them has a `model` and an `effort`). `models` are those to choose from, `[{model, costs: {low, medium, high}}]` with a cost for each effort, `efforts` are `low`, `medium` and `high`. `usual` and `precise` are
what the presets stand on, `{model, effort, cost}`, `null` when the server has no key. A cost is of a photo of a usual
meal, in millionths of a dollar, `null` when it is not known. `lost: true`: a model of the own choice is not offered any
more, so `cheap` holds until somebody chooses again. `revision` is the one of the account when the setting was read; whoever
shows it next to `GET /users` saves with the lower of the two, as somebody may have changed the account in between.

### The video of the help

`/video/napoveda.mp4` with its picture `/video/napoveda.jpg` and what it says in words `/video/napoveda.vtt` (WebVTT; `404` when
this version has none), files of the app like its pages (`web/video/`), so
no login is needed for them: nothing private may be in them. `GET` with `Range` for one piece answers `206` with `Content-Range`, `416` with
`Content-Range: bytes */SIZE` when nothing of it is in the file; more pieces at once or a range that makes no
sense get the whole file with `200`. `If-Range` takes the `ETag`. The service worker does not keep the video in the phone.

### Logging in by Google

A browser goes to Google and comes back to the page `/google` (not under `/api`) with `state` and `code`, or
with `error`, in the query. That page is the app: it takes them out of the address at once and sends them to
`finish`. One cookie (`food_google`, 15 minutes) ties it together, so only the browser that began can finish.

| Request | Body | Answer |
|---|---|---|
| `POST /login/google` | | `{address}`: where to send the browser |
| `POST /setup/google` | `{code, name}` | `{address}`; the first administrator, only with `"google": "only"` |
| `POST /google/link` | `{password, code?}` | `{address}`: Google will open the own account too |
| `POST /google/prove` | | `{address}`: only to prove who it is |
| `POST /login/google/finish` | `{state, code}` | `204`, logged in; `{done: "link"}` or `{done: "proof"}` |
| `GET /google` | | `{link: {email, used, since, ends} or null, proved}`: the own one, and for how many seconds the last proof holds |
| `POST /google/unlink` | `{password, code?}` | `204`, other devices are logged out and keys for shortcuts and for reading deleted. Works also with Google off on the server: `GET /google` still has the link then |
| `PUT /users/{id}/google` ᴬ | `{email, proof}` | `204`: this address opens the account, `null` none does. Whoever logged in by the one before is logged out and the keys for shortcuts and for reading are deleted. With `"google": "only"` everybody is, and an address also turns the second step off. Not for the own account |

- `409` with `"code": "lost_attempt"`: it was used already, has ended or began in another browser. Begin again.
  `503`: Google does not answer or does not know the app. `422`: Google did not confirm it, or its account opens
  nothing here; the sentence is always the same, so it does not tell who has an account.
- `since` is when it was added, in seconds since 1970. `used: false`: an administrator wrote the address and nobody has logged in with it yet. The first login with
  this verified address ties the account to that Google account; `email` is only a label then. Until then `ends` says when the invitation
  ends, 14 days after `since`; it is `null` once used.
- With `"google": "only"` everything with a password answers `409`. `POST /users`
  takes `email` instead of `password` and always needs `proof`. `proof` has no password (`{}`, or `{code}` with
  the second step on): the person must have come back from `POST /google/prove` in this session in the last 5
  minutes, else `422` with `proof_needed`. Sessions that a password has opened end when the app starts so. `422` also when the last administrator with Google would be lost.

### The second step of logging in

Off until the user turns it on. With it on, `POST /login` needs also `code`: six digits of an
authenticator app (TOTP, RFC 6238: SHA-1, steps of 30 seconds, one step of tolerance each way) or one
of the recovery codes. Send the name and the password alone first, as always:

- `422` without `code`: the name or the password is wrong, or the account is blocked, as without the second
  step. So the password alone is proved first and a code sent with a wrong one changes nothing.
- `422` with `"code": "code_needed"`: the password is right. Ask for the code on the same screen and send all
  three. A page that does not know this shows `message`, which asks to load it again.
- `422` with `"code": "wrong_code"` and `now`, the time of the server in seconds since 1970: the code is wrong
  or was used before. When `now` is more than 30 s away from the clock of the device, say that the two
  clocks differ and by how many minutes: codes of the app may be refused for that, recovery codes are not.

Every code works once: of two requests at the same time one gets in, and codes older than the last used one are
over. A login that stays needs no code again. Attempts are slowed down with `429` as for passwords; a right
password without a right code is a failed attempt too.

| Request | Body | Answer |
|---|---|---|
| `GET /second-step` | | `{state: "off"}`, `{state: "started"}` or `{state: "on", recovery_left, recovery_set, recovery_seen, since}`, `since` in seconds |
| `POST /second-step` | `{password}` | `{secret}`: base32 for the authenticator app. Nothing changes for logging in yet; repeated, it is another secret. It waits 15 minutes for its first code and ends with any change of the password. `409` when it is on |
| `POST /second-step/confirm` | `{code}` | `{recovery: [8 codes], recovery_set}`: on from now. `409` when it is on already, was not started or has ended, which is no attempt |
| `POST /second-step/recovery` | `{password, code}` | `{recovery: [8 codes], recovery_set}`, the old ones end; `409` when it is off |
| `POST /second-step/recovery/seen` | `{recovery_set}` | `204`: the person has these codes; `409` when they are not the present ones |
| `POST /second-step/off` | `{password, code}` | `204`; `409` when it is off |

- `code` may be a recovery code, but not for `confirm`. Case, spaces and dashes in it do not matter. A wrong code
  is `wrong_code` as above, a wrong password `422` without `code`; then the code is not used up.
- `secret` and `recovery` are in no other answer and come with `Cache-Control: no-store`. Do not store them. The
  answer with `recovery` may get lost, and a browser may then send the request once more by itself, which is
  refused (`409`, or `wrong_code` as the code is used). So after every refusal ask for the state: `recovery_set`
  is the number of the present set of codes, and another one than before means codes that nobody saw. Offer new ones.
- Send `recovery/seen` when the person has copied the codes or says so. Until then, or until one of them is used,
  `recovery_seen` is false: say that nobody confirmed them and offer new ones, however many are left.
- The link for the app is
  `otpauth://totp/HOST:NAME?secret=SECRET&issuer=HOST`, with `HOST` and `NAME` percent-encoded. The host as the
  issuer lets the Passwords app of an iPhone offer the right login.
- With `"google": "only"` there is no password in these bodies: the person must have come back from
  `POST /google/prove` as above, else `422` with `proof_needed`. `off` and `recovery` need the `code` as well. A login by Google never asks for
  the code, only what takes a `proof` does.
- Changing the own password and blocking leave it as it is. Only a reset by another administrator and
  `food reset-password` on the server turn it off, where only Google logs in a new address by another administrator and
  `food google NAME E-MAIL`.

## Sending a photo or a note

`POST /entries/analyse?meta=M&thumb=T` (something eaten),
`POST /queries?meta=M&thumb=T` ("Můžu tohle?") and `POST /drafts?meta=M&thumb=T`
([a recipe](#recipes-from-a-text-or-a-photo)). The body is binary:

1. `M` bytes of JSON: `{key, note?, date?, time?, meal?}`, for a query `{key, note?, asked?, reads?}`,
   for a recipe `{key, note?}`,
2. `T` bytes of the thumbnail, JPEG, at most 40 kB and 480 px,
3. the photo, JPEG, at most 600 kB and 1600 px (send 1280 px).

```js
const meta = new TextEncoder().encode(JSON.stringify({ key, note }));
fetch(`/api/entries/analyse?meta=${meta.length}&thumb=${small.size}`,
      { method: "POST", body: new Blob([meta, small, large]) });
```

**More photos of one meal** (only `POST /entries/analyse`, 2 to 4 of them; since 0.8.0): they become one entry with one
analysis, which counts as one against the daily limit. After the JSON comes the thumbnail and the photo of each,
in the order in which they are shown; instead of `thumb` the address has all their lengths:
`?meta=M&photos=T1,P1,T2,P2`. Each has the limits above. `422` when one of them is missing, incomplete or not
acceptable, and nothing is stored. The same photo twice is stored once.

Without a photo send only the JSON and `thumb=0`. A note has at most 500
characters, the text of a recipe 3000; a photo or a note is needed. `asked`: when the question was asked, in seconds since
1970, for one that waited in the phone; it becomes `created` of the query. A time to come counts
as now, one older than 7 days as 7 days ago. What is missing of `date`, `time` and
`meal` follows from the present moment. The answer comes at once, with
`analysis.state` `pending`; ask for the entry or the query again (every 1 to 2
seconds) until it is `done` or `failed`. Over the daily limit the thing is
stored too, as `failed` with `daily_limit`, and with `not_allowed` for an account whose limit is 0. When the limit is used up and 200 of them (every photo
of a meal counts) were stored in the last 24 hours, the next one gets `429` with a message and nothing is stored: keep it
and send it again later.

**Slow networks.** The body may pause for 40 s and take 3 minutes. Two uploads are
received at once; while another one waits for them, they may pause for 5 s and take
30 s more. A connection that ran out of time is closed without an answer: send the
same body with the same `key` again. One user may have 3 uploads on the way (received
or waiting); the next one gets `429` with a message, so send them one after another.

**Early refusals.** A refusal may come before the whole body was read (`401`, `422`
for a body that is too large or without a key on the server, `429`), and the browser then
often reports only a network error. After such an error call `GET /session`: when
its `state` is `in` and `analyses.available` is `true`, repeat the upload, otherwise
follow the state. The login is looked at again when the whole body has come: when it ended
meanwhile, the answer is `401` and nothing is stored.

### Analysis

```json
{ "state": "pending", "precise": false, "note": "dva rohlíky", "failure": null,
  "question": null, "answer": null, "correction": null, "photo": { "id": 7, "version": "0a1b2c3d4e5f6071", "large": true },
  "more_photos": [] }
```

| State | Meaning |
|---|---|
| `pending` | waits for its turn; survives a restart |
| `running` | the model works on it |
| `done` | values are filled in, or the user wrote their own |
| `failed` | `failure: {code, message}`; earlier values stay; offer another try. The `message` is of this kind of work: only that of a meal says that something is written |

Codes: `disabled`, `daily_limit`, `not_allowed` (the limit of the account is 0), `interrupted` (restart of the server during the
call), `bad_key` and `misconfigured` (for the administrator, another photo does not
help), `spending_limit` (whoever runs the app has spent what they allow the API for a month: it can be tried again
later, but not in a while; the reason and whose limit it is are in the log of the server), `busy`, `unavailable`, `timeout`, `bad_request` (the photo was not accepted),
`refused`, `too_long`, `unusable`, `no_food`, `no_label` (only of a query that `reads` a label: no table
of values that can be read; ask for another photo or for the values by hand). Nothing is ever sent again on its own.

`photo` is `null` without one. Pictures: `GET /photos/{id}/small/{version}` and
`/large/`. When `large` is `false`, the photo was deleted after 90 days, only the
thumbnail is left and the analysis cannot be repeated. `more_photos` has the others of the same meal in the same
shape, in their order; their `id` is the same and only the `version` tells them apart. A new analysis looks at all of them.

`question: {text, options: [2 to 3 texts]}` may come with a `done` entry (never
with a query or a recipe). It is optional: the entry is valid without an answer.

`POST /entries/{id}/analyse`, `POST /queries/{id}/analyse` and `POST /drafts/{id}/analyse` with
`{revision, precise?, answer?, note?, correction?}` run it again, always as one more
analysis of the daily limit:

- `precise: true` uses the stronger model. Without `precise` it is the usual one, but
  an `answer` goes to the model that asked.
- `answer` (at most 100 characters) to the question.
- `note` replaces the old one, an empty one deletes it. Without it the old one stays.
- `correction` (only of an entry, 1 to 200 characters, without `answer` and `note`): what is
  wrong in one sentence, "bylo to na másle, snědl jsem půl". The model gets this sentence and
  the present title, items and flags of the entry, no photo and no note, and changes only what
  the sentence says. So it works for every entry with values: also by hand, for a copy, and
  when the photo is gone. It never asks a question.

`analysis.correction` is the sentence of the last run, `null` when that was not a correction.
When a run failed, the values are as before and so is the open question (while it runs,
`question` is `null`). After a correction show `failure.message`, which says so, and offer the sentence for a change.
It also fails when the model left out an item it could not describe, or made the meal more than
ten times as big without a number in the sentence. When the sentence says what an item really is, the right food
replaces the wrong one. A new run
**without** `correction` starts from the photo and the note and replaces all of the food, with the changes of the user;
only [added fat](#added-fat) stays. An entry
that got its `analysis` only by a correction has neither: `422` for such a run, do not offer it
(`photo` is `null` and `note` is empty).

After a correction, and after a new run of an entry that had values, the entry has
`before_correction: {title, totals, fat_twice, anew}`, what it was before. `anew`: it was a new run, not a correction. `fat_twice`: it
brought a new item with fat although the user had added some with one tap, and that is still there. Ask whether to remove it.
`POST /entries/{id}/undo-correction` with `{revision}` puts all of that back, once, with
the open question of the estimate, but without proposed values that were refused in between; after a new run also the note that was there before it. `409`
when there is nothing to go back to or the analysis runs. Any other change of the content (by hand, by
a proposal) makes `before_correction` `null`; changing the date, time or meal does not.

`409` when it already runs. `422` with a message, and nothing changes, over the daily
limit, when the large photo is gone (except for a correction), and for a query with a dish that is already in
the diary (some `entry_id` is set), or a recipe that is saved already (`meal_id` is set): do not offer
it then.

### A note for a meal

`POST /entries/{id}/note` with `{key, mode, note}` → `Entry`: what the user says about the meal after it was sent.
`on_note` of the entry says what a note can do now. Tell it to the user before the note is saved, and send as `mode`
what you have told, also when the entry is another one by then:

| `on_note` | The entry | `mode` |
|---|---|---|
| `estimate` | all values are what the model found, or there are none yet | `estimate` |
| `unsure` | the same, but it is older than this version and the user may have changed it: say so | `estimate` |
| `either` | the user has changed the values (by hand, by a sentence, the portion, a proposal, added fat), or a correction just runs | `correction`, or `anew` when the user wants all of it estimated again |
| `correction` | no large photo and no text, or written by hand | `correction` |

- `estimate`: `note` (0 to 500 characters, not empty without a photo) is all that there is to say about the meal, so offer the
  old one (`analysis.note`) for a change. While the analysis is still `pending`, it starts with this note and is still one of the
  daily limit. Later it is one more analysis from the photo and this note, of a text from this note alone, by the model that
  did the last one, and its result replaces the food. When the values are not the model's own any more, it is a `correction` instead.
- `correction`: `note` (1 to 200 characters) says what is different, as `correction` of `analyse` does. It never becomes the note
  of the meal.
- `anew`: as `estimate`, and it replaces the changes of the user too. `422` without anything to estimate from.

An analysis and a correction both count against the daily limit, `422` when that is used up, both leave the values as they are
when they fail, and both can be taken back by `undo-correction`, an estimate with the note that was there before it.

No `revision` is needed. `key` is of this one note (8 to 64 letters, digits and hyphens): a request without an answer can be
repeated with it whatever has come between, and the same words with another key are another note. `409` while the analysis runs, or
a correction waits: ask for the entry until it ends, then send it again, but not at once. With `note` alone, as pages before this version
send it, it is only for the first analysis while that is `pending`, else `409`.

## Shortcuts of an iPhone

A shortcut cannot log in, so it has a personal key. The page manages the keys, the shortcut
uses one. How to make the shortcuts is in [zkratky.md](zkratky.md) (Czech), and
`tools/try-shortcut.py` sends the same requests without a phone.

| Request (logged in) | Body | Answer |
|---|---|---|
| `GET /shortcut-keys` | | `[{id, name, created, used, attempt}]`, the oldest first |
| `POST /shortcut-keys` | `{name, attempt?}`, a name of 1 to 40 characters | `{id, name, created, used, attempt, secret}`; `422` for a sixth key |
| `DELETE /shortcut-keys/{id}` | | `204`, the key stops working at once; `404` when it is not there |

- `secret` is 64 letters and digits. It is only in this answer, the server keeps its digest: show it
  once with a button to copy it. When the answer got lost, delete the key and make another one.
- `attempt` is a new random text of the page for each request, 8 to 64 letters, digits and hyphens. The list says
  it, so the page knows which keys its own lost request has made. Never decide that by the name: another page may
  just be showing a key of the same one.
- `created` and `used` are seconds since 1970. `used` is `null` until the first request with the
  key came, and later up to a minute behind. To say "it works", ask for the list until `used` of
  the new key is not `null`.
- A change or a reset of the password and blocking of the account delete all keys of the account.
  After `PUT /password` load the list again.

### Requests with a key

The four requests under `/api/quick` need the header `Authorization: Bearer SECRET`. The login
cookie does nothing there, and the key does nothing anywhere else.

| Request | Body | Answer |
|---|---|---|
| `POST /quick/meal` | `{photo?, thumb?, note?, taken?}` | `{ok, message, entry_id, done}` |
| `POST /quick/question` | `{photo?, thumb?, note?}` | `{ok, message, query_id, done}` |
| `PUT /quick/weight` | `{kg, date?}` | `{ok, message, saved}` |
| `GET /quick/today` | | `{ok, message, remind?, fat_left, kcal_left, missing_meal}` |

**Every answer has the status `200`**, also a refusal, because a phone may not hand over the
answer of any other. A shortcut shows `message` and needs nothing else.

- `message` is Czech, to be shown as it is in a notification.
- `ok`: was it done? A meal is done once it is written, also when its values are missing or still
  being computed. A question is not done when the analysis failed, a weight when it was not stored.
- `remind` is `message` once more when it is worth a notification nobody asked for: with
  `missing_meal` and with every refusal, so that a key that ended does not look like a day with
  nothing missing. Otherwise it is not there at all, never `null`.
- `code` is there only with `ok: false` and says why, for scripts:

| `code` | Means |
|---|---|
| `wrong_key` | the key is missing, wrong or deleted |
| `too_many_tries` | a pause after wrong keys; a right key gets through |
| `refused` | input that is refused, or the server has no key to the model |
| `too_many` | more uploads or requests than one person may have, or a weight after 3 unusual ones |
| `conflict` | the meal or the question of this photo or text was deleted since |
| `not_found` | the entry or the question was deleted while the request waited |
| `daily_limit`, `not_allowed`, `no_food`, `no_estimate` | a question without an answer; with `query_id` and `done: true` |
| `already_weighed`, `unusual_weight` | the weight was not stored; with `saved: false` |
| `failed` | a failure of the server, the log says more |

A refusal has only `ok`, `code`, `message` and `remind`, unless the table says otherwise. Other statuses come
only when no shortcut that was made right can cause them: `404` with a `message` and
`remind` for a wrong address or method, `421` a foreign host, `403` a foreign origin. The log of the server counts a wrong key
among the failed logins, at most one line in ten seconds.

The server reads the body also when it refuses it (up to 8 MB), so that the phone gets the sentence
and not a broken connection.

Grams of fat and energy in `message` are whole and rounded as on the pages, only a weight has
tenths. The numbers next to `message` keep theirs.

**A meal and a question** take the same way as from the page: the same uploads, limits,
analysis and verdict, and the entry looks like any other.

- JSON of at most 900 kB. `photo` and `thumb` are JPEG in base64, line breaks inside do not matter.
  Decoded they have the limits of "Sending a photo or a note": 600 kB and 1600 px, 40 kB and 480 px.
  A photo needs its `thumb`; the server does not resize pictures. An empty text or `null` is as if
  it was not there. A photo or a note is needed. Turn the photo before it is encoded: the server
  drops metadata, and with them how it was held.
- `taken`: when the photo was taken, ISO 8601 with an offset (`2026-03-01T12:10:00+01:00`); without an
  offset it is the time zone of the server. The day, the time and the kind of the meal follow from
  it. Missing or in the future, it is now. Older than 7 days it is refused.
- The answer waits at most 20 seconds for the values. `done: false`: they are still being computed
  and the sentence says so. `done: true`: nothing more will come, `message` has the result or why
  there is none. Of one person at most 5 requests wait and of all 24, the others are answered at
  once with `done: false`.
- **Sent twice.** The same photo (its bytes without metadata) is one meal for 60 days, also when it
  comes twice at once. As a question it is one question a day. The same text is one within 2
  minutes. A repeated request whose analysis failed starts it again, as one more of the daily limit.
- Over the daily limit the meal is written without values, as from the page.

**A weight**: `kg` is a number or a text such as `"81,5 kg"`, with a comma or a dot; another unit is
refused. `date` is a day or a time as in `taken`, today when missing. The weight is stored only when the
day has none and it is not unusual. Otherwise nothing changes, `ok` and `saved` are
`false` and `message` says why. For a day that has a weight the answer is the same whatever `kg` is.
A day more than 7 days ago is `refused` before anything is looked up. After 3 `unusual_weight` in a
day the key can send no weight until the next day (`too_many`), so nobody finds the usual one by trying.

**What a key can read** is today and what it sent itself. No answer has a weight from the diary, and
the sentence about a meal of another day has only its own values: the level and the rest would depend
on what else was eaten then.

**Today**: `fat_left` in grams and `kcal_left` as in a day, `null` without the diet or a target.
`missing_meal`: `"dinner"` from 20:00 or else `"lunch"` from 15:00, when something was written
today but not this kind, else `null`.

## Reading with a key

A program of a person, on their own computer, reads their meals with a personal key and so never learns
the password. `tools/download-diary.py` does it. The page manages the keys.

| Request (logged in) | Body | Answer |
|---|---|---|
| `GET /reading-keys` | | `[{id, name, created, used, ends, attempt}]`, the oldest first, also those that have ended |
| `POST /reading-keys` | `{name, attempt?, days?, proof}` | the same of the new one with `secret`; `422` for a fourth key |
| `DELETE /reading-keys/{id}` | | `204`, the key stops working at once; `404` when it is not there |

- `name` has 1 to 40 characters, `days` is 1 to 90, 30 when it is missing. `ends` is in seconds since 1970 as `created`
  and `used`. A key that has ended opens nothing, does not count among the three and disappears with the next new one.
- `proof` is as in "Accounts": `{password, code?}`, with `"google": "only"` only `{code?}` after `/google/prove`.
  Without it `422` with the `code` `proof_needed` or `code_needed`.
- Everything else as with the keys for shortcuts: `secret` is only in this one answer, and a change or a reset of the
  password, blocking of the account and taking its Google away delete all of them.

### Requests with such a key

They need the header `Authorization: Bearer SECRET`. The login cookie does nothing here, a key for shortcuts
neither, and this key does nothing anywhere else. Only `GET`: other methods, also `HEAD`, are `405`.

| Request | Answer |
|---|---|
| `GET /read/entries?from=&to=&after=` | `{account, open_food_facts, entries, next}`: at most 20 entries of at most 366 days, the oldest first |
| `GET /read/photos/{id}/{size}/{version}` | a JPEG, `size` is `large` or `small`; `404` when it is not there or is not of this account |

`account` is a number that stays the same with every key of the account, so that a program does not mix two diaries.
While `next` is not `null`, ask for the same days with `after` = `next`. It is a place in time, so nothing is read
twice or left out when an entry is deleted meanwhile. `open_food_facts` is the credit that their licence wants
wherever their values go.

An entry has `id, revision, date, time, meal, title, items, totals, unknown, portion, flags` as in "Entries", and

- `estimate`: what was asked and what came of it, `null` when no model was asked: written by hand, copied, from an own
  meal or a product. It has `state, precise, note, failure, question, correction` as an `Analysis`, and
  - `confidence` of the values that a model gave last,
  - `answered`: `{question, answer}`, the last question that was answered,
  - `photos`: all of them, `[{id, version, large}]`. Without `large` only the small one is left.
  - `first_answer` and `last_answer`: what the model said, whatever became of the entry since. Each is
    `{model, correction, note, title, confidence, items}` or `null`, see below.
- `before_correction`: `{title, totals, items}` from before the last correction by a sentence or the last new estimate,
  whichever came later, else `null`. It is forgotten with any other change.
- `changed_by_hand`: is there anything in the present values from the hand of the person: a title, an item, flags, an
  accepted proposal, another portion or added fat? A correction by a sentence is none by itself, but what was changed
  before it stays changed. `null` when nobody can tell: of some entries from before 0.13.0, and of an entry without a
  photo and a note.

Two answers of the model are kept as the app read them, before a change by hand, by a proposal or by a sentence:

| `first_answer` | `last_answer` | Means |
|---|---|---|
| an answer | `null` | the model has answered once |
| an answer | an answer | more than once: the first time and the last time, those between are not kept |
| `null` | an answer | answered already before the server kept answers, nobody knows how; this is the last one since |
| `null` | `null` | there was no answer, or none since they are kept |

`correction` is `true` when the model was asked to change the entry by a sentence, so it saw no photo and its answer is
no estimate of its own; `false` when it estimated from the photo, the note and the answer to its question. `note` is what
that very answer was made from: the note or the text of the meal then, or the sentence when `correction` is `true`. The
`note` of the estimate may be a later one. It is `null` for answers from before 0.13.0. To judge the recognition, compare
`items` of an answer with `correction: false` with the `items` of the entry. `model` is the name by which the model
answered. They are in the order in which they were asked for. An answer that came after the entry was changed by hand
is kept too, the entry then stays as the person left it. A run that failed is no answer and changes neither. Taking a correction back does not either.

Weights, waists, troubles, the profile, limits and verdicts are left out on purpose. A `note`
may still say anything, it is what the person wrote.

- `401`: the key is missing, wrong, deleted or has ended, also for an address that does not exist.
- `429`: more than 300 requests in a minute of one account, or a pause after wrong keys; a right key does not wait for these.
- `421` a foreign host. All answers are `no-store`. A wrong key counts among the failed logins in the log of the server.

## Undo by key

`DELETE /keys/{key}` → `204`: takes back the request with that key, for when its answer did not
arrive and no id is known.

- What the request made is deleted: the entry with its photo, all copies, the query (entries made
  from it stay), the own meal or recipe (entries made from it stay, its draft can be saved again), the
  draft, the trouble. Then the key is used up: a later request with it gets the `409`
  "Tohle už bylo smazané." and does nothing.
- It works before the request arrives too, also when its upload is on the way or its analysis
  runs. Repeated, it is `204` again.
- A dish eaten twice under two keys is one entry. Undo with either key deletes it and uses up
  both: "undo" means that the dish is not in the diary. The dish can be eaten again with a new
  key.
- At most 200 keys at a time may be used up before their request came, then `429`. They expire
  after 60 days as the others. The key of another user is one that did not come yet.

## Entries

```json
{ "id": 12, "revision": 2, "date": "2026-03-01", "time": "12:10", "meal": "lunch",
  "title": "Kuře s rýží",
  "items": [{ "name": "rýže", "grams": 180, "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1,
              "saturated_fat": 0.3, "sugars": 0.1, "salt": null }],
  "totals": { "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1,
              "saturated_fat": 0.3, "sugars": 0.1, "salt": null }, "unknown": [],
  "portion": 1, "flags": ["fried"], "confidence": "medium", "label": null,
  "verdict": { "level": "careful", "reason": "Smažené.", "causes": ["flags"], "portion": null, "meal_so_far": null,
               "too_fat": false, "alone": null },
  "after": { "fat": 18.5, "kcal": 620 }, "analysis": null, "trouble": null, "proposals": [],
  "before_correction": null, "on_note": "correction", "added_fat": null }
```

- `meal`: `breakfast`, `morning_snack`, `lunch`, `afternoon_snack`, `dinner`, `late_snack`.
- `portion`: how many times the meal that was estimated or written at first the `items`
  stand for, `1` at first. Only a note for the page: `items` and `totals` are already
  multiplied. To change it from 1 to 1.5, send the items times 1.5 and `portion: 1.5`.
  A copy keeps it, a new estimate sets it back to 1. More than 0, at most 20, rounded to four
  decimals: 100 g of a recipe with portions of 350 g are `0.2857`. Show at most two.
- `unknown`: names of what else was in it, though nobody knows its values; mostly `[]`, from a
  [recipe](#own-meals-and-recipes) maybe not. It is in no sum, so with something there never show
  `totals`, `after` or the verdict as complete. To fill one in, send it as an item and leave it out of `unknown`.
- `flags`: a list of `fried`, `fatty_meat`, `cream`, `alcohol`, `spicy`, `bloating`;
  `[]` when none applies, `null` when nobody knows (by hand without an answer, or
  analysed with the diet off).
- `fat_high` is the upper estimate of fat; limits and verdicts count with it.
- `saturated_fat`, `sugars` and `salt`, in grams, are with every item and every sum (`totals`, `per_portion`,
  `per_100`; the other examples here leave them out). They are only to be shown: no limit, verdict, goal or advice
  counts with them. **`null` is unknown, not zero**, and all that was written before version 13 of the
  database has them unknown. A sum in which only some of the parts say one has what is known and the name
  of it in `at_least`, `["saturated_fat", "salt"]`: show "aspoň". `at_least` is missing when nothing is in it.
  Unsaturated fat is stored nowhere: show `fat` without `saturated_fat`, as "asi".
- `confidence`: `low`, `medium`, `high`, or `null` for an entry by hand.
- `verdict` only with the diet on and with items. The limit of a meal is for all that is eaten
  at one meal, so the fat counts together with that of the entries before it at the same
  meal: those with the same `meal` on the same day, without a pause of more than 4 hours. So a
  snack at 00:20 and one at 23:50 are two meals. `level`: `avoid` when the likely fat is over the limit of a meal;
  `careful` when the upper estimate is over two thirds of it or over what is left of the day,
  with any flag, with unknown flags, and with something `unknown`; else `ok`. Food with at most 1 g of
  fat by the upper estimate (an apple) is judged only on its own: the meal and the day never
  make it worse, though it counts in their sums.
- `verdict.meal_so_far` = `{meal, fat, fat_high, missing}`: what those entries before it
  brought, `null` when there are none. `missing`: how many of them have no values or not all: then say
  that the meal may already have more fat than the app knows.
- `verdict.causes`: why, in the order of the sentence in `reason`, empty for `ok`:
  `meal` (its own fat against the limit of a meal, or two thirds of it) or `meal_so_far` (it is
  so bad only together with what was eaten before; the sentence then says the sum: "S tím, co
  už bylo k obědu, až 19 g tuku, limit na jídlo je 15 g."), `day` (over what was left of the day: "S tím, co už
  ten den bylo, je to až 66 g tuku, limit na den je 60 g."), `flags`, `unknown_flags` (the sentence says it only when
  nothing is said before it, so ask by the cause), `incomplete` (something in it is `unknown`: "Hodnoty nejsou
  úplné, tuku může být víc."), `doubt` (only for a [barcode](#barcodes): some value is doubtful).
- `verdict.portion`: how much of it fits by the upper estimate both what was left of the limit
  of the meal and what was left of the day. `null`: all of it. Else one of the numbers `0.75`,
  `0.67`, `0.5`, `0.33`, `0.25`, or `0` when not even a quarter fits. The server counts
  with exact thirds. With the cause `incomplete` it is about the known part only: `null` does not mean that all
  of it fits, and a number is the most, not what surely fits.
- `verdict.said`: what to say about the food itself in a diary, the same as in a notification of Shortcuts: `fine`,
  `fine_alone` (fine, only what was eaten before it is over the limit), `too_fat`, `edge` (it may be over by the upper
  estimate), `fits` (the fat fits, but it is not gentle), `ungentle` or `unsure` (nobody knows the flags).
- `verdict.too_fat`: by the upper estimate it is over the limit of a meal without anything else.
- `verdict.alone` = `{level, reason, causes}`: the food judged by itself, as if nothing had been eaten
  before it. Only when its meal was over the limit already without it and it made neither the
  meal nor the day worse: it does not take the likely fat of the meal over the limit when only the upper
  estimate was, nor the day over its limit. Never with `too_fat` nor with a doubtful value. Then show this
  verdict at the food and say that the meal was over the limit before it (`meal_so_far.fat_high` of
  `limits.meal`). It is the same as for any food: `careful` with a flag, with unknown flags or with more than two
  thirds of the limit, so only `ok` is fine. `level`, `reason`, `causes` and `portion` next to it stay as they are
  and are what the meal, the statistics, the report and the exports count with.
- `after`: what is left of the day with this counted together with everything else eaten
  that day, never below zero. `fat` is `null` with the diet off, `kcal` without a target,
  all of `after` without items. Energy never changes a verdict.
- `analysis` is `null` for an entry by hand or a copy.
- `label: {name, per_100: Values}`: a product read from its package, waits for a decision.
- `trouble`: the meal did not agree with the user, see [Troubles](#troubles-after-a-meal).
- `proposals`: better values for estimated items, see [Remembered values](#remembered-values).
- `before_correction: {title, totals, fat_twice, anew}`: the last correction by a sentence or the last new estimate can be taken back.
- `on_note`: what [a note](#a-note-for-a-meal) would do now, `estimate`, `unsure`, `either` or `correction`.
- `added_fat`: oil, butter or a dressing that the user added, see [Added fat](#added-fat).

| Request | Body | Answer |
|---|---|---|
| `POST /entries` | `{key, date?, time?, meal?, title?, portion?, flags?, items, unknown?}` | `Entry` |
| `GET /entries/{id}` | | `Entry` |
| `PUT /entries/{id}` | `{revision, date, time, meal?, title, portion?, flags, items, unknown?}` | `Entry` |
| `DELETE /entries/{id}?revision=` | | `204`, with its photo; with the optional `revision` only the entry that was shown: `409` with `code: "entry_changed"` when it is another one meanwhile |
| `POST /entries/{id}/copy` | `{key, date?, time?, meal?}` | the new `Entry` |
| `GET /entries/{id}/again?date=&time=&meal=` | | what it would be if it was eaten again then (without them now): `{title, totals, flags, unknown, verdict, after, diet, energy}` as for [an amount of an own meal](#own-meals-and-recipes); nothing is written |
| `POST /entries/{id}/copies` | `{key, dates, time?, meal?}` | the new `[Entry]` in the order of dates |
| `POST /entries/{id}/note` | `{key, mode, note}` | `Entry`, see [A note for a meal](#a-note-for-a-meal) |
| `POST /entries/{id}/skip-question` | `{revision}` | `Entry` |
| `POST /entries/{id}/trouble` | `{key?, strength?, hours?, note?}` | `Trouble`; marked already: the one there is, unchanged |
| `POST /entries/{id}/proposal` | `{revision, position, apply}` | `Entry`, the item replaced or left, the proposal gone |
| `POST /entries/{id}/undo-correction` | `{revision}` | `Entry` as before its last correction or new estimate |
| `POST /entries/{id}/added-fat` | `{revision, grams}` | `Entry` with so much [added fat](#added-fat), `null` takes it back |
| `POST /entries/{id}/label` | `{revision, save, code?, unit?}` | `{food: Food or null, entry}`; saving replaces a food of the same name, which keeps its codes; `code` is remembered with it; `unit: "ml"` when the table on the package is for 100 ml |

`date` may be at most 7 days after the server's day (the clock of the server may be behind that of
the phone, or the phone in a time zone that is ahead) and not before the year 2000, else `422`. A day takes at most 60 entries, one more is `422`
(days of older versions may have more, they are shown and exported whole). This holds wherever an entry gets its
date: here, in `/entries/analyse`, and when a dish of a query or an own meal is eaten.

`copies` writes the entry to 1 to 14 days, once to each (a repeated date counts once). It
writes either all or none. Without `time` and `meal` they are those of the copied entry, not
of the present. One `key` stands for all copies: repeated, it returns those that were not
deleted since, `409` when all were.

All names in one entry, of items and `unknown`, have together at most 4000 bytes in UTF-8, which 30 names
of 100 Czech letters fit in; more is `422`.

`items` (1 to 30) are either whole, `{name, grams, kcal, protein, carbs, fat,
fat_high?, fiber?, saturated_fat?, sugars?, salt?, flags?, unit?, source?, code?}`, or a portion of an own food, `{food_id, grams}`,
or of what a [barcode](#barcodes) stands for, `{code, grams}`. Without
a `title` the entry is called after its first item.

`saturated_fat`, `sugars` and `salt` are unknown when they are `null`, so send `null` for what the user left empty.
Missing is something else, one by one: an older page does not know them. In a `PUT` a missing one stays as it is known of
the same item (its name and its values in a gram did not change), for the new amount; anywhere else it is unknown. A `null` holds also when the amount changes, and nothing fills it again, not even the package of a product. None may be negative or more than the food weighs, `saturated_fat` not over `fat` and `sugars` not
over `carbs`, all with half a gram in 100 g for rounding (what is over within that is cut); else `422`.

An item in an answer may have four more fields. They are missing when there is nothing to say:

- `unit`: `"ml"` when `grams` is not a weight but millilitres (a drink by its package). Missing: grams.
  Never add the two up; energy and nutrients are in kcal and grams with both.
- `source`: where the values come from, `open_food_facts` or `own_food`. Missing: an estimate or
  written by hand. With `open_food_facts` show "Open Food Facts" at the item.
  A basic food of the pages has none: the server does not know their list.
- `code`: the barcode it was written by.
- `added`: `true` for the [added fat](#added-fat).

Send them back as they came. The server keeps `source` and `code` only while the values are still
those of that food (another amount is fine), so an item changed by hand is the user's own again. A
changed entry also keeps them, and `unit`, when the page leaves them out. When an item with a `source` is only another
amount of the stored one, or the `portion` of the entry times what its food has now, the server counts its values from the
food, so they may differ from the sent ones, which were multiplied from rounded numbers. Not when the food has other values
by now, nor when a value was changed by hand. An estimate has only the rounded ones.

`flags` of the entry are what the user says about all of it. When they are `null` or
missing, they follow from the items: from own foods, from `flags` of whole items,
as `/recent` gives them, and for a [barcode](#barcodes) from what the user said the last time. If any of those is unknown and the others have none, they are
unknown. So ask "nothing of this applies?" only when `flags` is `null`.

`unknown` has at most 30 names of 1 to 100 characters, nearly the same ones are kept once. Missing in a `PUT` it stays, only
without those that are among the new items under the same name; `[]` says that nothing is unknown any more.
Whoever writes an entry again from its items must send its `unknown` too; a copy has it by itself. A new
estimate empties it, a correction by a sentence treats it as a `PUT` without it.

`PUT` replaces everything, only a missing `portion` stays as it was and a missing `meal` follows
from `time`, as with a new entry. Changing the
title, portion, flags or items while the analysis
is `pending` or `running` cancels it: what the user wrote wins. Changing only the
date, time or meal does not (send the content as it was, also empty).

### Added fat

An estimate counts fat that the photo does not show only in its careful `fat_high`. A user who knows about a spoon of oil,
butter or a dressing adds it with one tap. It is an item of its own, the last one of `items`, over what is there; the
other items stay as they are. Nobody asks for it.

```json
"items": [{ "name": "kuřecí prsa", "grams": 150, "kcal": 165, "protein": 34, "carbs": 0, "fat": 2.7, "fat_high": 4, "fiber": 0 },
          { "name": "tuk navíc", "grams": 13.5, "kcal": 122, "protein": 0, "carbs": 0, "fat": 13.5, "fat_high": 13.5, "fiber": 0, "added": true }],
"added_fat": { "position": 1, "grams": 13.5 }
```

- `added_fat` is `null` when there is none. A query and a recipe never have it.
- `position` is the place of the item in `items`. Only that item has `added: true`.
- `grams` is what was sent, for one whole portion: choose the marked button by it. The item is of the present `portion`.

`POST /entries/{id}/added-fat` with `{revision, grams}`: `grams` of **one whole portion**, 0 to 100 (the web app
offers a teaspoon as 5 and a tablespoon as 10), instead of what was added before. `null` or 0 takes it back: the item is
gone and all is as it was. Its energy is 9 kcal in a gram, and the verdict, the sums and what is left follow. No model is asked and nothing
of the daily limit is spent. Flags stay. Every entry with items can have it, also one written by hand. `409` for another
`revision` and while an analysis runs, `422` for an entry without items, for another amount,
and for taking it back when nothing else is in the meal: delete the entry then. `before_correction` is
`null` then.

- In a `PUT` send the item back **with `added: true` as long as the user did not change it**. The server ignores its values
  then and computes them for the `portion` of the request, so no portion and back changes it. When the user changes the
  item, leave `added` out: it is an item as any other then and `added_fat` is `null`. The same happens when a page that does
  not know the field sends the entry back. An item that is left out is gone. `422` for two such items, and for one when the
  entry has no `added_fat`. Its place is always the last one.
- Send `added_fat: {grams}` along with that item, as the page got it (`position` may stay): then it is so much in one whole portion,
  also when another window has changed it or taken it back meanwhile and the user saves over that. Without the item it says nothing.
- A copy has it too. A new estimate leaves it.
- For a correction by a sentence it is an ingredient as any other: "snědl jsem půl" halves it, "bylo to nasucho" takes it
  away. When the model makes a range of it, it stays as an ordinary item and `added_fat` is `null`.
- An own meal, a recipe and a new entry from `items` have it as an ordinary ingredient, without `added`; one with 0 g (of a
  very small portion) is left out. Send it there as it is in the entry.
- It has no proposal, it is never remembered in `/corrections`, and it is not in `/recent` nor in what repeats before
  troubles. It counts in all sums, in `fat_sources` and in the exports.

### Remembered values

When the user changes the fat (`fat` or `fat_high`) or the energy of an estimated item, not only how much of the item
there is, the server remembers all its values in 100 g under its name. After a change of the energy alone a fat that was
corrected before stays, with the new energy; without such a fat only the energy is offered, with the rest of the new estimate. A change of anything else is not remembered and leaves what is remembered as it is. When a later estimate has an item of the same
or nearly the same name (without regard to case, accents, order of words and endings like
rohlík/rohlíky) and noticeably different values, the entry has a proposal. Numbers belong to the
name, "Jogurt 0 %" is not "Jogurt 10 %", but an amount does not: "2 rohlíky", "150 g rýže",
"vejce 2 ks". Own foods are looked at first, and the very same name before a similar one. Values of a dry food are not offered for a cooked
one nor the other way round: when one has at least 230 kcal in 100 g without the energy of its fat (9 kcal in a gram) and the other 1.5 times less. So ordinary jam is not offered for a light one either. Nothing is ever replaced silently and the model is told nothing.

```json
"proposals": [{ "position": 0, "source": "correction",
                "item": { "name": "rýže", "grams": 180, "kcal": 210, "protein": 5, "carbs": 46, "fat": 0.5, "fat_high": 1, "fiber": 1 } }]
```

- `position` is the place in `items` (from 0), `item` what would be there: the same weight, other
  values. `source`: `correction` or `food` (an own food, the item takes its name too).
- `POST /entries/{id}/proposal` with `apply: true` puts it there, `false` refuses it. Changing
  only the portion or other items keeps a proposal. So does changing neither the fat nor the energy of its item; what was changed is then in the proposal too, unless that is an own food. `409` while an analysis of the entry runs: do
  not offer it then.

| Request | Answer |
|---|---|
| `GET /corrections` | `[{id, name, per_100: Values}]` by name, at most 500; the oldest go first |
| `DELETE /corrections/{id}` | `204`, not offered again; entries stay |

## Troubles after a meal

"Nesedlo mi to." Never sent to the model, never a diagnosis.

```json
{ "id": 4, "revision": 1, "entry_id": 12, "date": "2026-03-01", "time": "14:10",
  "written": 1772370900, "strength": 2, "hours": 2, "note": "tlak vpravo" }
```

- With `entry_id` it belongs to a meal, one to each at most, and is in its entry as `trouble`.
  Without one (`null`) it only has a time and is in the day under `troubles`.
- `strength`: 1 to 3 or `null`. `hours`: how long after the meal it came, 0 to 48 or `null`,
  always `null` without a meal; `422` when so much time has not passed since the meal yet, by the time that really
  passed, also in the nights when the clock is moved (not checked for a meal later than the server's present). `note`: at most 200 characters, may be empty.
- `date` and `time`: when it came. With a meal it is the time of the meal plus `hours`, so it
  moves with the entry.
- `written`: when it was written or changed the last time, in seconds since 1970. `null` when the request that
  made it had no `key`, or 60 days later.

| Request | Body | Answer |
|---|---|---|
| `POST /entries/{id}/trouble` | `{key?, strength?, hours?, note?}`, `{}` for one tap | `Trouble` |
| `POST /troubles` | `{key, date?, time?, strength?, note?}` | `Trouble`; at most 20 a day |
| `GET /troubles?from=&to=` | | `[Trouble]` of both kinds from the latest, at most 366 days |
| `PUT /troubles/{id}` | `{revision, date?, time?, strength, hours, note}` | `Trouble`; `date` and `time` only without a meal, missing ones stay |
| `DELETE /troubles/{id}` | | `204`, also to undo the tap |

With a `key` marking can be repeated and [taken back](#undo-by-key) like the other requests:

- `DELETE /keys/{key}` deletes the trouble that this request made, also when it was changed since.
  Before the request arrives it uses the key up: the late request gets the `409` and marks nothing.
- An entry that was marked already keeps its trouble with its values: marking again changes
  nothing, so there is nothing to restore, and taking that request back changes nothing either.
  Only the request that made the trouble, or `DELETE /troubles/{id}`, takes it away. So repeat a
  request without an answer with the **same** key, not with a new one.
- A key of another entry or of another kind of request is refused with `409`.

Marking does not change the `revision` of the entry. Deleting the entry deletes its trouble too:
say so before. A copy of an entry has none.

### What repeats before troubles

`GET /troubles/patterns?from=&to=` (at most 366 days). With tens of thousands of different foods in the
period, which no ordinary diary has, it is a `422` with a message to choose a shorter one, and so is
`GET /report`: they would not fit in the memory of the server.

```json
{ "from": "2026-01-01", "to": "2026-03-01", "troubles": 5, "window_hours": 6, "minimum": 3,
  "all": { "times": 160, "before": 9 },
  "meals": [{ "name": "Smažený sýr", "times": 5, "before": 3, "others": { "times": 35, "before": 0 } }],
  "items": [{ "name": "majonéza", "times": 6, "before": 4, "others": { "times": 34, "before": 0 } }],
  "flags": [{ "flag": "fried", "times": 8, "before": 5, "others": { "times": 60, "before": 1 } }],
  "fat": { "limit": 15, "over": { "times": 20, "before": 6 }, "within": { "times": 140, "before": 3 },
           "average_before": 22.4, "average_others": 9.8, "stands_out": true },
  "always": { "fat": false, "meals": [], "flags": [],
              "items": [{ "name": "chléb", "times": 60, "before": 5, "others": { "times": 0, "before": 0 } }] } }
```

- `troubles` are those that came in the period, as in `GET /troubles`. Everything eaten at one
  kind of meal of a day counts as one meal here, unless there was a pause of more than 4 hours. Something is *before a trouble* when it was marked
  itself, or eaten at most `window_hours` before a trouble without a meal. `times`: how often it
  was eaten, `before`: how many of these times before a trouble.
- `others` are meals **of the same kinds** without it: dinners with dinners. So say "3 z 5" and
  "ostatní takové chody 0 z 35". What is eaten at every dinner has no others and is never listed,
  see `always`.
- `always`: what was before at least `minimum` different troubles too, but is eaten at all meals of
  the kinds that were before them, or at all but one or two. Nobody can tell whether it matters:
  there is nothing to compare it with. Its numbers are of these kinds of meals only. `fat`: nearly
  all of these meals are over the limit of a meal. At most 10 of each. Say it when nothing is
  listed, instead of "nic nevyčnívá": "Chléb je u každé večeře, takže nejde poznat, jestli na něm
  záleží."
- Listed is only what was before at least `minimum` different troubles, at least twice as often as
  the others and more often than chance explains, with regard to how many things were compared
  (Fisher's exact test, Bonferroni and Tarone). What stands out only because it is eaten with
  something listed is left out. An ingredient that was eaten only in a listed dish is left out too,
  here and in `always`: the dish says the same. One that is in other meals as well stays. At most 10 of each, the least likely by chance first.
- For that test the same thing within 2 days, like leftovers, is one case of at most 6 days, and only
  its first day counts; `times` and `before` are still all meals. So something can say "3 z 5" and
  not be listed. What goes on longer is the next case, so food of every other day is seen too.
  In simulated diaries where food and troubles have nothing in common at most 5 of 100 list
  anything and at most 1 of 100 the fat, also when both come in rows of days or food by a habit
  (every day, every other day, on weekdays). It takes time: a dinner eaten every 6 days with
  troubles after 60 % of them is listed within 2 months in about 3 diaries of 4, within 3 in 9 of 10.
  What was eaten *because* of a bad week (tea, dry bread) cannot be told from a cause.
  When troubles and the menu both follow the days of the week (troubles on Mondays, the same
  dinner on Sundays), that dinner can be listed: the calendar really connects them.
- `fat` compares meals by the upper estimate with the limit of a meal of the profile (also with
  the diet off, then its usual value). A meal with something `unknown` in it is left out, unless what is known is
  over the limit already: so `over` and `within` may be fewer than `all`. It is what to think of first: with `stands_out` show it
  above the lists, without it only as numbers, not as a finding. The averages are in grams a meal,
  over the same kinds of meals, `null` when there is nothing to compare. `null` as a whole with
  fewer than `minimum` troubles, and when no meal is over the limit or all are: there is nothing to
  compare, so say nothing about fat (when nearly all are, `always.fat` does).
- **Nothing listed and `stands_out` false is the usual answer**: "Zatím nic nevyčnívá." With fewer
  `troubles` than `minimum` say that more records are needed. Accuse nothing.
- It is a count, not a cause: other food of the same time gets into it as well. Say so.

## Queries

"May I eat this?" Never counted in days, statistics or the export. A query with
its photo is deleted after 30 days.

```json
{ "id": 3, "revision": 2, "created": 1772360000,
  "diet": { "limits": { "meal": 15, "day": 50 }, "eaten": 31.5, "left": 18.5, "missing": 0,
            "meal_so_far": { "meal": "lunch", "fat": 0, "fat_high": 0, "missing": 0 },
            "now": { "meal": "lunch", "left": 15 } },
  "nothing_left": null,
  "dishes": [{ "position": 1, "title": "Kuře s rýží", "items": [], "totals": {}, "flags": [],
               "tip": "Bez omáčky.", "typical": true, "verdict": { "level": "ok", "reason": "Nejvýš 8 g tuku.", "causes": [], "portion": null, "meal_so_far": null,
                                                                  "too_fat": false, "alone": null },
               "after": { "fat": 10.5, "kcal": 480 }, "entry_id": null, "written": null }],
  "energy": { "target": 1800, "eaten": 885, "left": 915, "missing": 0 },
  "reads": "dishes", "label": null, "analysis": {} }
```

- 1 to 20 `dishes`, with the diet on from the most suitable one (see also `nothing_left`), else in the order
  of the menu. `position` (from 0) names a dish, it is not its place in the list.
- Verdicts are made at every reading, from the limits, what was eaten today and what was eaten
  today at the meal that is usual at the present time of the day (without a pause of more than 4
  hours, as above, also with what is written for a little later). When nothing of that kind was
  written in the 4 hours before now, the next meal of that kind that is written for later today
  counts: the food would be a part of it. That is `diet.meal_so_far`, always there with the diet, with zeros when nothing was; in the verdict of a dish it is
  `null` then.
  Without the diet `verdict` and `diet` are `null`.
- `diet.now` = `{meal, left}`: the most fat, by the upper estimate, that still fits, the smaller of what is left
  of the present meal and of the day.
- `nothing_left` = `{limit, lightest}` when nothing at all is left of the limit of the `day` or, with something left of
  the day, of the `meal`; else `null`. Counted without the dishes of the query that were eaten, like the order.
  All dishes would be over then, so they come from the one with the least fat by the upper estimate, those without
  values last. `lightest` is the `position` of the first one, `null` when even that one is `too_fat` or
  nobody knows its values: then recommend none. Mark the others by their `too_fat`.
- `typical`: the values are only usual for a dish of that name; say so.
- `tip` may be `null`; it says how to make the dish lighter, never how much of it to eat (that is
  `verdict.portion`) nor that it is fine then: the verdict holds. `entry_id` is set when the dish was eaten.
- `written` = `{portion, totals}` of that entry as it is in the diary now, `null` while
  there is none. `items`, `totals` and `flags` stay those of the whole dish, but `verdict`
  and `after` of an eaten dish are those of its entry, also when it was eaten on another day:
  then `after` is about that day.
- The order does not change by eating a dish of the query: what was eaten of it does not count
  for the order.
- `energy` and `after` are as in a day and an entry, for today: "tímhle 435 kcal, pak dnes
  zbývá 480".

| Request | Body | Answer |
|---|---|---|
| `GET /queries?before=ID` | | `[Query]`, the latest 20 older than `before` |
| `GET /queries/{id}` | | `Query` |
| `DELETE /queries/{id}` | | `204`; entries made from it stay |
| `POST /queries/{id}/dishes/{position}/eat` | `{key?, revision, date?, time?, meal?, portion?}` | the `Entry`; tapped twice, the same one; `409` while the analysis runs again |

`portion` (as in an entry, 1 when missing) multiplies the items, so "half of it" needs no
second request.

The `key` is looked up first, before the revision and the query itself. With the same key again
the answer is the same entry as it is now, `409` when it was deleted. A dish that was already
eaten under another key gives its entry as it is now, and the key points to it too. So the
`portion` in the answer may be another one than was sent: change it with `PUT`. When the query
is gone (`404`), write the dish by `POST /entries` with the same `key`: if the first request did
arrive, it returns that entry and nothing counts twice.

### Reading a table of values

`POST /queries` with `"reads": "label"` in the JSON only reads the nutrition table on the photo, to fill in the
form of a food: `422` without a photo. The same queue, `key`, polling, daily limit, new run and deletion as any
other query, but it is not in the list `GET /queries`, and nothing gets to the diary or to the own foods. Another
word in `reads` is `422`; without it, it is `dishes`. `dishes` is always `[]`, and when it is `done`:

```json
{ "reads": "label", "dishes": [],
  "label": { "name": "Ovesné sušenky, Mlýnek", "unit": "g",
             "per_100": { "kcal": 452, "protein": 7.5, "carbs": 62, "fat": 18, "fat_high": 18, "fiber": 6,
                          "saturated_fat": 8, "sugars": 24, "salt": 0.6 },
             "missing": [], "doubts": [], "flags": null, "is_open": true } }
```

- `per_100` (in 100 of `unit`, `g` or `ml`), `missing` and `doubts` are as in the `product` of a barcode, made by
  the same checks: energy in kJ is converted, values of a portion are computed for 100, and what cannot be is
  `null` with a doubt. A table of nothing but zeros is true here (water), so there is no `empty`. **`null` is unknown, not zero**: fill in the form with what is known and let the user add
  the rest. Show the sentences of `doubts` by the form. `name` is `null` when it is not on the photo.
- `flags` are those that the fat and the name make evident, as in the `product` of a barcode, else `null`.
  `is_open`, here and there: not every word of the name is known to be harmless, so ask even when another name of
  the same has no flags. It is `true` as well when something else than the name speaks about the flags of the
  product: a category, alcohol, another brand or the fat. An own food with its code does not hide that.
  A label without a name is not open: it says nothing against what is known.
  Do not save evident flags in the food, only what the user said: they are told anew each time.
- Save it by `POST /foods` (or `PUT /foods/{id}`) with the `codes`, after the user looked at it.
- `label` is `null` until then, and of a query about dishes. `failed` with `no_label`: no table that can be read.

## Barcodes

The phone reads the code, or the user types the digits, and only the digits are sent.

`GET /barcodes/{code}` says what it is and how much of it is fine. **Nothing is written**, so this is
"Můžu tohle?" and the first step of writing it down at once. It does not count in the daily limit of
analyses. All parameters are optional:

- `amount=150`: judges another amount.
- `flags=fried,spicy`: judges it with these flags instead of those it knows; empty (`flags=`) is "none of
  them". An unknown name is `422`. For this answer only: they are remembered by the entry that is then
  written with these `flags`. Send `amount` with it, else the suggested one is judged.
- With `amount` or `flags` everything in the answer is computed again, and nobody outside is asked: `404`
  when the server does not know the code (any more).
- `date`, `time`, `meal`: when it is to be eaten, as in an entry; without them now.

```json
{ "code": "8590000000015", "state": "found", "message": null,
  "product": { "source": "open_food_facts", "food": null, "name": "Bílý jogurt krémový 3 %, Luční", "brand": "Luční",
               "quantity": "150 g", "unit": "g",
               "per_100": { "kcal": 66, "protein": 4.1, "carbs": 5.2, "fat": 3, "fat_high": 3, "fiber": null,
                            "saturated_fat": 1.9, "sugars": 5.2, "salt": 0.1 },
               "missing": [], "serving": null, "package": 150, "flags": null, "flags_from": null, "doubts": [],
               "credit": { "name": "Open Food Facts", "url": "https://world.openfoodfacts.org/product/8590000000015",
                           "licence": "ODbL 1.0", "licence_url": "https://opendatacommons.org/licenses/odbl/1-0/",
                           "fetched": "2026-12-24" } },
  "amount": { "value": 150, "unit": "g", "from": "package" },
  "item": { "name": "Bílý jogurt krémový 3 %, Luční", "grams": 150, "kcal": 99, "protein": 6.2, "carbs": 7.8, "fat": 4.5,
            "fat_high": 4.5, "fiber": 0, "source": "open_food_facts", "code": "8590000000015" },
  "verdict": { "level": "careful", "reason": "Zkontroluj, jestli to není smažené nebo ostré.", "causes": ["unknown_flags"],
               "portion": null, "meal_so_far": null, "too_fat": false, "alone": null },
  "after": { "fat": 14, "kcal": 516 }, "most": 501,
  "diet": {}, "energy": {} }
```

**Codes.** EAN-13, EAN-8, UPC-A and UPC-E, spaces and hyphens do not matter. `code` in the answer is
the one form the server uses (13 digits, or 8 of an EAN-8): use that one from then on. A wrong check
digit or length is `422` with a message: the code was read or typed wrongly, scan it again.

**`state`.** Always `200`, and never a dead end. With another state than `found`, `message` says what
happened and what to do, and `product`, `amount`, `item`, `verdict`, `after` and `most` are `null`:

| State | Meaning |
|---|---|
| `found` | see `product`; `message` only when something is missing on it |
| `not_found` | neither the user nor Open Food Facts knows it |
| `unavailable` | Open Food Facts does not answer or answers nonsense; scanning again may help |
| `busy` | too many questions in a minute, theirs or ours; scanning again in a minute helps |
| `disabled` | the server may not ask (`FOOD_OPEN_FOOD_FACTS=off`); own foods and what it knew before are found |
| `shop_code` | an EAN-13 or UPC-A that the shop printed itself, with the weight or the price (it begins with 2, 02 or 04): it means nothing elsewhere, nobody is asked and it cannot be remembered; take a photo |

After `not_found`, `unavailable`, `busy` and `disabled` offer two ways, both remember the code:

- by hand: `POST /foods` with `codes: [code]`, or `PUT /foods/{id}` with the code added to `codes` of a
  food that the user already has;
- a photo of the nutrition table: `POST /entries/analyse`, and when the entry has a `label`,
  `POST /entries/{id}/label` with `save: true` and the `code`.

**Order.** Own foods first, then what the server got from Open Food Facts before, then Open Food Facts,
once for each product. A code that they do not know is not asked about again for 10 minutes. After 30
days a scan asks again; when that fails or takes over 2 seconds, the older values stay and `fetched` says how
old they are. A new product may take up to 15 seconds, usually about one: show that it is looking. All users
have 10 questions a minute together and each at most 6 of them, then it is `busy`. Only the digits are
sent there, only by the server, nothing about the user. What was found is kept for all users of the server
without a name: who scans the same can tell from `fetched` or the speed that somebody scanned it before.

**`product`**

- `source`: `own_food` (then `food` is the whole `Food`, to be changed by `PUT /foods/{id}`) or
  `open_food_facts` (then `credit` must be on the page: its `name` as a link to `url`, and `licence` linked
  to `licence_url`). The other one of the two is `null`.
- `per_100`: in 100 of `unit`. `fat_high` is more than `fat` when the fat is doubted: then say both ("0 g,
  možná až 3,2 g"), never only `fat`. It is written into the entry as with an estimate, so the doubt also
  counts in the day, in copies, suggestions and the export. **`null` is unknown, not zero.**
  `missing`: which of `kcal`, `protein`, `carbs` and `fat` are unknown. With any of them there is nothing to compute with: `item`, `verdict`,
  `after` and `most` are `null` and writing it by its code is `422`. Offer "Doplnit podle obalu": a form
  filled with what is known, saved by `POST /foods` with the code. An unknown `fiber` counts as 0, as
  everywhere. `saturated_fat`, `sugars` and `salt` are only to be shown; the entry gets them, but not one that is more than there can be.
- `serving` and `package`: in `unit`, `null` when unknown or in the other unit.
- `flags`, by which the `verdict` is, and `flags_from`, who said them:
  - `own_food`: the user, in the own food; these win.
  - `last`: the user, the last time: the flags of the latest entry with nothing but this code in it, where
    the user said them (sent as `flags`; what followed from something else or was guessed by the model
    does not count). Show them as chosen ("jako minule") and let them be changed. An empty list is an answer too.
  - `product`: nobody, but it is evident. Either from the fat and the name, when every word of it is
    known to be harmless: a few kinds (jam, honey, sugar, syrup, lemonade, mineral water, juice, rice cakes, plain
    sweets), most fruits, plain flavours, colours and amounts. With at most 0.5 g in 100 such food
    has none, unless a category hints at something else; potato crisps told in the same way with their usual fat
    (20 to 45 g) are `fried`. Plain milk, yogurt, curd, kefir and buttermilk with less than 11 g of fat have none
    either, even when the energy is lower than the values make, unless a category or brand says that it is of
    plants, fried, condensed, powdered, flavoured or with fruit, sweeteners (polyols) are declared, or the per cent
    in the name are not its fat (more than 1 g apart); how fat they are, the `verdict` counts as always.
    A product kept before this was known is asked about, and looked up again at the next scan, however fresh it
    is, because what may speak against its name was not kept. Anything else is asked about. An own food without `flags` is told the
    same way. Values that do not fit together, as the energy of a spirit, tell nothing. Or its categories in Open Food Facts settle them: plain yogurt, milk, water, lemonade, fruit
    juice, fresh fruit and common fresh vegetables, plain rice and flour have none (`[]`), beer and wine have
    `alcohol`, cream `cream`. Only when every
    category is one that is known to belong to such food, the fat is what it usually has, nothing is missing and there
    is no doubt (besides `prepared`); anything else stays `null`. Declared alcohol counts more than the category:
    above 1.2 % `alcohol` is added, from 0.5 to 1.2 %, unclear, or under that in a beer, they stay `null`. Do not ask
    when they are settled, but let them be changed.
  - `null`, and `flags` are `null` as well: nobody, so the best verdict is `careful` with the cause
    `unknown_flags`. Ask "Je v tom něco z tohohle?" and send the answer as `flags` of the entry, `[]` for
    "Nic z toho": the next scan has them.
  - `asked`: the parameter. So after a tap on "Nic z toho" ask again with `flags=` to show the right verdict.
- `doubts`: `[{code, message}]`, why the values may be wrong. Show the sentences and say "Zkontroluj to
  podle obalu", with the same form as above. Never for own foods. With any of them the `verdict` is at best
  `careful`, with the cause `doubt`; its `reason` says nothing about them, so show both.

| Doubt | Meaning |
|---|---|
| `impossible` | a value that cannot be was thrown away, it is `null` now |
| `kj_as_kcal` | the energy was given in kJ as if it were kcal, it is converted: the kJ of the label prove it, or it cannot be otherwise |
| `unclear_energy` | the energy is in kJ, or some fat is missing, and nobody can tell which: `kcal` is `null` now, and `fat` too when it was given as 0 |
| `two_energies` | the kJ and the kcal on the label are not the same energy; the higher one counts and is in `kcal` |
| `more_energy` | more energy than the nutrients have; `fat_high` is the fat that would explain it. Not for alcoholic drinks, by their category in Open Food Facts, unless no such drink has so much alcohol. The sentence mentions alcohol only for something in `ml` whose category is not known, with at most 1 g of protein and 0.5 g of fat: a yogurt drink is none |
| `energy` | less energy than the nutrients have (also right with sweeteners) |
| `saturated_fat` | more saturated fat than fat: the fat is wrong, it is `null` now |
| `parts` | more sugars than carbohydrates |
| `per_serving` | a serving and 100 g have the same values, or the same energy on a photo of a label; `fat_high` is the fat if they are of the serving |
| `prepared` | the values are true, but of the food as prepared, not as sold; see below |
| `empty` | all is zero, nobody filled it in: all is `null` now (water: save it as an own food) |
| `not_per_100` | the values are not said to be of 100 g or 100 ml: all is `null` now |
| `approximate` | a value is only "about"; `fat_high` has what labels may be wrong by when it is the fat |
| `fat_fell` | the fat was much higher the last time, when nothing spoke against it; that is `fat_high` now. The first scan after a day asks again: when the fat is still the same, it is true and the doubt ends |

**Prepared food** (an instant soup, cocoa made with milk): Open Food Facts has only values of the prepared
food; those of the food as sold win when it has both. So every amount is of the prepared food, as it was
eaten, not of the powder: the `name` says so ("Instantní polévka, Hrnek, po přípravě"), in the entry too, the
sentence of the doubt asks for that amount, and `package` is `null` (`quantity` is still what is printed on it).
`amount` is the last one or the `serving`, when that is surely of the prepared food, else `usual`: then ask how
much it was. All else is computed as for any other product; written down, it is a usual entry.

**`amount`** is what to offer first, `from` says why: `last` (what this user had the last time with this
code, not of the powder when it is prepared now or the other way), `serving` (of the package), `package` (all of it, when it is at most 250 g or 500 ml), `usual`
(100), `asked` (the parameter). Always let the user change it.

- `item`: what would be written. `verdict` and `after` are as in a dish of a query, for this amount with
  what was eaten before; `diet` and `energy` too, they are there with every state.
- `most`: the largest whole amount that fits both what is left of the limit of the meal and what is left
  of the day ("vejde se nejvýš 180 g"). `0`: nothing is left, or not even one gram fits. `null`: there is no such limit (diet off,
  no fat, more than 5 kg), or the fat is not known. It is computed from `fat_high`, only about fat, flags
  do not change it. Of that amount `verdict.portion` is `null`. With nothing left the
  verdict of a trifle (at most 1 g of fat) may still be `ok`.

**Writing it down** is a usual entry: `POST /entries` with `{key, date?, time?, meal?, flags?, items:
[{code, grams, source?}]}`. So everything that holds for entries holds: repeating with the same `key`, undo by key,
copies, own meals, `/recent`. The code can also be one of more items or be added by `PUT`. The entry has
its own copy of the values. Own foods win here too. Without `flags` the entry gets those that the scan
shows; send `flags` when the user said or changed them, that is what the next scan has. Nobody outside is
asked: `422` for a code that the server does not know, so scan it first.

Send the `source` of the scanned `product`. When the code stands for something else by now (an own food
was made or deleted meanwhile), nothing is written: `409` with `code: "other_product"` and `item`, what would be
written now. Show it and ask; repeat with the same `key` and `item.source`. Without `source` it is
written as it is now.

**Correcting a product**: `POST /foods` with the right values and the code. From then on the scan finds
the own food; entries stay as they were. Deleting that food brings Open Food Facts back.

## Products by name

`POST /products/search` with `{ "text": "hollandia jogurt" }` finds products in Open Food Facts for who has neither
the package nor its barcode. **Only after a deliberate tap, never while typing**: they allow 10 searches a minute from
one address and block those who ask more. It is a `POST` so that the words are in no log of addresses.

```json
{ "state": "found", "message": null,
  "products": [{ "code": "8590000000015", "name": "Bílý jogurt krémový 3 %, Luční", "quantity": "150 g", "unit": "g",
                 "per_100": { "kcal": 66, "fat": 3, "fat_high": 3 } }],
  "credit": { "name": "Open Food Facts", "url": "https://world.openfoodfacts.org",
              "licence": "ODbL 1.0", "licence_url": "https://opendatacommons.org/licenses/odbl/1-0/" } }
```

- `text`: at most 80 characters. The first six different words of 2 to 30 letters and digits count, whatever their
  case, accents and endings. Without such a word it is `422` with a message.
- `state` is `found`, `not_found`, `unavailable`, `busy` or `disabled`, always with `200` and with the meanings that
  they have for a [barcode](#barcodes). Without `found` the `products` are empty, `credit` is `null` and `message` is a
  Czech sentence to be shown. Keep the button after `unavailable` and `busy`, the same question may succeed later.
- Accents matter to their search, which is why words are also looked for with one or two letters changed. That finds
  "selský" for "selsky", but short words lose: "cocka" may not find "čočka". The message of `not_found` says so.
- `products`: at most 20, those sold in the Czech Republic first. Every word is in the name or in the brand. `name` has the
  brand in it, which their search often knows only without accents. `per_100` has only what is there to choose by, the
  rest comes with the barcode. In it **`null` is unknown, not zero**: mark those without `fat`. `fat_high` is more than `fat` when the fat is doubted, as with a barcode. A `fat` of 0 comes
  only with the energy, protein and carbohydrates that it was compared with, else it is `null`.
- `credit` must be on the page with them.
- They are only for choosing: then ask for [`GET /barcodes/{code}`](#barcodes) and go on as after a scan. Its name and values may
  differ a little, those are the right ones. That holds for a meal put together by hand too: show the `doubts` of the
  product at its item, and leave out the amount of prepared food that nobody knows.

All users have 8 searches a minute together and each at most 5 of them, apart from those for barcodes. An answer is
remembered for a day, "nothing" for 10 minutes, only in memory and for everybody; two people who look for the same at
once make one question. A search may take up to 15 seconds, usually under one. Only the words go there, only from the
server; the answer is read up to 128 kB.

## Own meals and recipes

A meal kept under a name, to be written again with one tap. It has its own copy of the
values: neither side changes the other later. **A recipe is an own meal for more portions**, nothing
else: `items` are all that went into the pot, `portions` for how many it is. So whatever holds for own
meals holds for recipes, and there is one list. An own meal that is no recipe has `portions` 1.

```json
{ "id": 5, "revision": 1, "title": "Kuřecí rizoto", "flags": [],
  "items": [{ "name": "kuřecí prsa", "grams": 300, "kcal": 330, "protein": 69, "carbs": 0, "fat": 5.4, "fat_high": 9, "fiber": 0 },
            { "name": "olej", "grams": 20, "kcal": 180, "protein": 0, "carbs": 0, "fat": 20, "fat_high": 24, "fiber": 0 },
            { "name": "rýže", "grams": 200, "kcal": 700, "protein": 14, "carbs": 156, "fat": 1.2, "fat_high": 1.6, "fiber": 2.8 }],
  "totals": { "kcal": 1210, "protein": 83, "carbs": 156, "fat": 26.6, "fat_high": 34.6, "fiber": 2.8 },
  "unknown": [],
  "portions": 4, "cooked_grams": 1100,
  "per_portion": { "kcal": 303, "protein": 20.8, "carbs": 39, "fat": 6.7, "fat_high": 8.7, "fiber": 0.7 },
  "per_100": { "kcal": 110, "protein": 7.5, "carbs": 14.2, "fat": 2.4, "fat_high": 3.1, "fiber": 0.3 } }
```

- `items` and `totals` are of the whole pot. **Show `per_portion`**: that is what one tap writes. It is
  the sum of the items of such an entry, so it may differ from a share of `totals` by the rounding of
  the items, a few tenths.
- `portions`: a whole number from 1 to 100.
- `cooked_grams`: what all of the finished food weighs, without the pot, 1 to 20 000, or `null` when nobody
  weighed it. Then `per_100` is `null` too and it can be eaten only by portions. Never fill it in from the weights of the
  ingredients: water boils away and rice soaks it up. It changes `per_100` and what grams stand for,
  never `totals` nor `per_portion`. `422` when the food would weigh less than what is in it.
- `unknown`: names of ingredients whose values nobody knows, as in an [entry](#entries). They are in no sum: with some,
  say at `totals`, `per_portion` and `per_100` that they are not complete ("bez: chilli olej"). It can be saved
  and eaten so; the entry gets the names, a verdict at best `careful` and counts as `missing` in its day.
- Fiber that nobody knows counts as 0, as in entries.

| Request | Body | Answer |
|---|---|---|
| `GET /meals` | | `[Meal]` by title, at most 200, each with `kinds` and `usual_at` as in `/recent`, and `pot_left` |
| `POST /meals` | `{key, entry_id, title?, portions?, cooked_grams?}` | `Meal` with the items, flags and `unknown` the entry has now, and its title when `title` is missing or blank; `409` when the title exists |
| `POST /meals` | `{key, items, unknown?, title?, flags?, portions?, cooked_grams?, draft_id?}`, items as in an entry | the same with these items |
| `GET /meals/{id}` | | some of it before it is eaten, see below |
| `PUT /meals/{id}` | `{revision, title, flags, items, unknown?, portions?, cooked_grams?}`, items as in an entry | `Meal`; to rename it send the rest as it was |
| `DELETE /meals/{id}` | | `204`; entries made from it stay |
| `POST /meals/{id}/eat` | `{key, revision?, date?, time?, meal?, portion?, grams?}` | the new `Entry` with so much of the items |

- Without `portions` a new one has 1: a meal as it was eaten, as before recipes. **From an entry** the
  items are always the whole pot. So when the entry is one plate, leave `portions` out (`cooked_grams` is then the weight
  of that plate); when it is all that was cooked, say for how many it was. An entry without values
  cannot be saved (`422`).
- `PUT` without `portions` keeps them; without `unknown` as in an entry. Without `cooked_grams` it keeps the weight only while the items are
  the same: with other ones nobody knows it any more, so it becomes `null`. `null` forgets it.
- `pot_left`: how many portions are most likely left of a pot that is begun: `portions` without those
  written from it, also the ones put aside for the next days. A pot goes on while no more than 3 days are between two portions; one
  that is finished stays so, and what is written up to the 3rd day after it was begun is not from a new one. `null` when none is begun or left, for a meal of one
  portion, and when troubles came after at least a half of all the times. The diary does not know who else ate from it, so say "by what is written".
- **Eating**: `portion` is how many portions, 1 when neither is there, more than 0 and at most 20.
  `grams` is how much of the finished food instead, 1 to 5000 and at most 20 portions; `422` without
  `cooked_grams` and with both. The entry has each item in that share, its own copy of the values, and says in
  `portion` how many portions it is, also for grams. A later change of the recipe changes no entry.
- With `revision` nothing is written when the recipe is another one than the page showed (`409`): send
  it whenever values or a verdict were on the page. The `key` is looked up first, so a repeated request
  returns its entry also after such a change.

### Before it is eaten

`GET /meals/{id}` with `portion` or `grams` as in eating, and `date`, `time`, `meal` as in an entry (now
when missing). Nothing is written:

```json
{ "meal": { "id": 5, "revision": 1, "title": "Kuřecí rizoto" },
  "amount": { "portion": 1.5, "grams": 412.5 },
  "items": [], "totals": { "kcal": 454, "protein": 31.2, "carbs": 58.5, "fat": 10, "fat_high": 13, "fiber": 1.1 },
  "verdict": { "level": "careful", "reason": "Až 13 g tuku z 15 g na jídlo.", "causes": ["meal"], "portion": null, "meal_so_far": null },
  "after": { "fat": 37, "kcal": 1156 }, "most": 475,
  "lighter": { "name": "olej", "positions": [1], "fat": 7.5, "fat_high": 9, "incomplete": false,
               "half": { "totals": {}, "portion": null }, "without": { "totals": {}, "portion": null } },
  "diet": {}, "energy": {} }
```

- `meal` is the whole `Meal`. `items` and `totals` are exactly what eating this amount writes. `amount` has both
  numbers, `grams` is `null` when the finished food was not weighed.
- `verdict`, `after`, `diet` and `energy` are as for a dish of a query, for the time that was asked for.
- **With something in `meal.unknown`** the verdict is at best `careful` with the cause `incomplete`, `most` is always `null`
  and `lighter.incomplete` is `true`: the unknown ingredient may bring more fat than the one named. Never say that
  it fits.
- `most`: the largest whole number of grams that fits both what is left of the limit of the meal and of the
  day, only about fat, as with a [barcode](#barcodes). `0`: nothing fits. `null`: there is no such limit, the food was not
  weighed, something in it is unknown, or even the most that may be eaten at once fits (5000 g or 20 portions); `verdict.portion` says how much of the asked amount fits.
- `lighter`: what brings the most fat by the upper estimate, computed, and what the same share of the pot
  would have with `half` of it and `without` it. `fat` and `fat_high` are what it brings into this amount;
  ingredients of nearly the same name are one, `positions` are their places in `items`. `portion` is how much of that would
  fit, as in a verdict; `null`: all of it, or there is no limit. It says nothing about flags: nobody knows which
  ingredient they are about. `null` when it brings at most 1 g, or there is nothing else in the pot.
  To really cook it so, change the items by `PUT`; the food must be weighed again then.

### Recipes from a text or a photo

`POST /drafts?meta=M&thumb=T` with `{key, note?}` and perhaps a photo of the recipe, as in
[Sending a photo or a note](#sending-a-photo-or-a-note): the same limits, states, failures and the same
daily limit. The text keeps its lines. The answer is a draft; ask for it until its `analysis` is over. **It is no
recipe yet**: the user looks at it, changes what is wrong and saves it.

```json
{ "id": 3, "revision": 2, "created": 1772360000, "title": "Kuřecí rizoto", "flags": [], "items": [], "unknown": ["chilli pasta"],
  "totals": {}, "portions": 4, "cooked_grams": null, "per_portion": {}, "per_100": null, "confidence": "medium",
  "proposals": [], "meal_id": null, "analysis": {} }
```

- Before the first estimate `title` is empty, `items` is `[]` and `totals`, `portions` and `confidence` are `null`.
  After a failed new one the earlier recipe stays.
- `unknown` as in a recipe: what could not be read or recognised. Let the user fill each in as an item, leave it
  out, or keep it unknown. Salt, spices, herbs and water are items with zeros, not unknown.
- `portions` is `null` when the recipe does not say for how many it is: ask. `per_portion` is `null` then.
- `cooked_grams` only when the text or the photo says it, never an estimate. Show it to be confirmed.
- `proposals` as in an [entry](#remembered-values): what the user has better values for. To accept one put its
  `item` in the place of the present one; there is no request for it.

| Request | Body | Answer |
|---|---|---|
| `GET /drafts` | | the latest 20 `[Draft]` that are not saved yet |
| `GET /drafts/{id}` | | `Draft` |
| `POST /drafts/{id}/analyse` | `{revision, precise?, note?}` | `Draft`, one more analysis; `422` for a saved one |
| `DELETE /drafts/{id}` | | `204`; the recipe saved from it stays |

**Saving** is `POST /meals` with `draft_id`, `items`, `unknown`, `title`, `flags`, `portions` and `cooked_grams` as the user
confirmed them; send the unchanged ones too. `unknown` (`[]` when there is nothing) and `portions` are needed here, else
`422`: the draft may have been read again meanwhile, so it says nothing for them. `409` while its analysis runs and when it was
saved already, also from another phone (`meal_id` says as what). When that recipe is deleted or taken back, the
draft is open again. A draft is deleted with its photo after 30 days, saved or not.

## Days and statistics

| Request | Answer |
|---|---|
| `GET /days/{date}` | `{date, target, totals, missing, diet, now, energy, meals, entries, troubles, strong}`, entries in the order of time |
| `GET /weeks/{date}` | the balance of the last 7 days, see below |
| `GET /quarters/{date}` | 13 weeks up to that day, see below |
| `GET /statistics?from=&to=` | see below, at most 366 days |
| `GET /summary?date=` | the last finished week, see below |
| `GET /nourishment?from=&to=` | fiber, protein and regular meals, at most 366 days, see below |
| `GET /suggestions?meal=` | what to eat now, see below |
| `GET /report?from=&to=` | everything for a printed report, at most 92 days, see below |
| `GET /recent` | `{items, meals}`, see below |
| `GET /eaten?known=` | the same of the whole last year, to be found by name |
| `GET /eaten/item?name=` | `{item}`: of `/eaten` the one of exactly this name, or `null` |
| `GET /export/csv?from=&to=`, `GET /export/json?from=&to=` | a file to download, use a plain link |

`target` = `{kcal, protein, carbs, fat, fiber, bounds}` or `null` when the profile is not
filled in, see the profile. `diet` is as in a query, without `meal_so_far` and `now`, `null` with the diet
off. `now` = `{meal, left}` is that of a query, only for today and with the diet, else `null`: "teď nejvýš
12 g na svačinu". `energy` is
`{target, eaten, left, missing}` in kcal, `null` without a target; `left` is never below
zero, when `eaten` is over `target` say by how much, without blame.

`meals` sums up the entries of each kind of meal, in the order of the day, only kinds
that have an entry:

```json
[{ "meal": "lunch", "fat_high": 17.5, "missing": 0,
   "verdict": { "level": "careful", "reason": "Až 17,5 g tuku, limit na jídlo je 15 g.", "causes": ["meal"], "portion": 0.75 } }]
```

This `verdict` compares only the fat of all of it with the limit of a meal: no flags and
no limit of the day. It is `null` with the diet off and when no entry of that kind has
values. With a pause of more than 4 hours in one kind there are more meals of it: `fat_high` is
still the sum of the day, and `verdict` is that of the worst of them,
by the level and then by `fat_high`.

`troubles` of a day are those without a meal; the others are in their entries. `strong` are the ones of
`strength` 3, of both kinds, that came on this day or in the 7 days before it: for the words about calling for help.

The JSON export has `weights: [{date, kg}]` and `waists: [{date, cm}]` of the period too, and at its end `own_meals`: all own meals and
recipes whatever the period is, `[{title, flags, items, unknown, totals, portions, cooked_grams, per_portion, per_100}]`. What is `unknown` in an
entry has its names in the JSON and in the CSV a row with a name and empty numbers.
The own use of the model (`GET /usage`) is in neither.
When something goes wrong on the way, the connection breaks off without the end of the answer, so the browser
reports a failed download and not a whole file.

Neither export has the photos, questions to the model, drafts of recipes, the profile with its targets, own foods
or remembered values; the CSV has no own meals either.
The CSV has no weights and no notes of the entries: say so next to the links, and that a backup
is made otherwise.

The exports have the troubles too: in JSON `trouble: {strength, hours, note}` or `null` in each
entry and those without a meal in `troubles` at the end; in CSV in four columns ("Potíže" has
"ano"), in every row of the entry like its title, and those without a meal in rows of their own at
the end. The waist is in the column "Pas (cm)", each in a row of its own after all others with only the
day and that cell. The last three columns are "Nasycené tuky (g)", "Cukry (g)" and "Sůl (g)" of the item, empty when
unknown; new columns come only at the end, so that older spreadsheets go on. Texts of the user are always in quotes, and `=`, `+`, `-` and `@` where a cell could begin
(also after a comma inside the text) have an apostrophe before them, so that no spreadsheet runs
them as a formula.

Values from Open Food Facts are marked in both, as their licence wants: in JSON by `source`, `code`
and `unit` of the items and by one sentence in `open_food_facts` at the top, in CSV by the three
columns before the waist, "Jednotka" (g or ml), "Zdroj hodnot" ("Open Food Facts (ODbL)", "vlastní potravina" or empty
for an estimate and what was written by hand) and "Čárový kód".

**`missing`** is the number of entries without values (analysis waiting or failed) or with only some of
them (something in the entry is `unknown`; what is known is in the sums).
Their fat is not zero but unknown: with `missing` above 0 show the totals, `left` and
averages as incomplete.

```json
{ "days": [{ "date": "2026-03-01", "kcal": 1800, "protein": 80, "carbs": 220, "fat": 41, "fat_high": 52, "fiber": 20, "missing": 1, "finished": true, "complete": false, "untold": ["saturated_fat", "sugars", "salt"] }],
  "all": { "from": "2026-03-01", "to": "2026-03-07", "days": 7, "written": 1, "complete": 0, "enough": false, "over": 1, "average": null, "total": null,
           "details": { "saturated_fat": null, "sugars": null, "salt": null, "at_least": ["saturated_fat", "sugars", "salt"], "days": { "saturated_fat": 0, "sugars": 0, "salt": 0 } },
           "energy_from": null },
  "missing": 1, "target": null, "fat_limit": 50,
  "fat_sources": [{ "title": "Smažený sýr", "fat": 62, "fat_high": 75, "count": 2, "incomplete": false,
                    "entry": { "id": 31, "date": "2026-03-01" } }] }
```

- **Today is not over**, so nothing that is averaged over days or counts them (`all` here,
  the last 7 days, the last finished week, the report, the proposal of energy) ever counts it, nor
  a later day with something written ahead. They are the same whether the period ends today or
  yesterday. Today is still among `days`, with `finished` = `false`: say "dnešek ještě
  neskončil", and leave it out when you count days over the limit.
- `days` has only days with an entry. `complete` as in the last 7 days. `missing` and
  `fat_sources` are of the whole period with today.
- `all` says what the diary knows of the days that are over: `days` is how many they are, `written` have
  an entry, `complete` are whole.
  - `average` is of the **complete** days only, `null` without one: a day with something missing would
    make it look better than it was. Always say on how many days it stands. `enough`: at least 3 of them.
  - `total` is of the same days together. Of one or two days say it instead of the average: "jen 2 celé dny ze 7,
    dohromady měly 60 g tuku".
  - `over`: written days over `fat_limit` by the upper estimate, `null` with the diet off. Days that are not
    complete are there too, as more food would only add to them. The others of them may have been over as
    well: with `written` above `complete` say "nejméně", and never that all days were within the limit.
  - `details`: the averages of `saturated_fat`, `sugars` and `salt`, each only of the complete days whose food
    mostly says it (see `untold`), `days` of them; `null` with fewer than 3 such days. Older entries say none of them, so
    those in `average`, which are of all complete days, may be far too low: show these instead, with how many
    days they stand on. `null` is unknown, not 0; `days` says why: none, or only one or two. Those in `at_least` (left out when empty) have some
    food that does not say them: say "aspoň".
  - `energy_from`: from what the energy of the complete days was, in whole per cent; `null` without such a day.
    `fat` (9 kcal in a gram, by the **likely** fat, as the energy is the likely one too), `carbs` and `protein` (4 kcal);
    `rest` is all else: fiber, alcohol, and what estimates do not agree in. These four always make 100 together.
    `fat_high` is the share by the upper estimate, out of the same energy, and is not in that sum. When it is more than `fat`
    show both, "11 až 36 %": the limit counts with the upper one. Never say that little fat is fine by `fat` alone. Show it with the average, when there are `enough` days.
    It is only information: no limit and no advice stands on it.
- `untold` of a day are those of `saturated_fat`, `sugars` and `salt` that much of its food (over a fifth of the fat, of the
  carbohydrates, of the energy, in this order) does not say. Of a day without any fat (carbohydrates) all of its food has to say it. Leave them out of a chart: what is known of them would look like a low number.
- `fat_sources`: up to five titles that brought the most fat in the period, with the `entry` that had
  the most of it, `count` is how many times. They are in the order of `fat`, or of a third of `fat_high`
  when that is more: so doubtful food is there too, and its `fat` may be 0. Show the range then. `incomplete` as in `/recent`: some of
  them has something `unknown`, so say "nejméně" with the fat.
  Empty when nothing had any fat.

### The last 7 days

```json
{ "from": "2026-02-22", "to": "2026-02-28", "days": 5,
  "energy": { "eaten": 9100, "target": 9000, "difference": 100 },
  "fat": { "eaten": 210, "target": 250, "difference": -40 },
  "low_days": 0, "low_under": 1253, "eat_more": null, "all": {} }
```

- `all` says the same of these 7 days as `all` of `/statistics` of its period: averages of all values, and from what the energy was.
- `to` is the asked day, at the latest yesterday: today is not over, so it would look like
  too little.
- Only **complete** days count, `days` says how many: they are over, all their entries have values
  and at least two of the three main meals (`breakfast`, `lunch`, `dinner`) are written. Without a
  breakfast a `morning_snack` counts as it (a late breakfast); no other snack makes up for a main
  meal. `complete` means the same everywhere below. `target` is that of a day times `days`, so all
  7 days give 7 times the target. Say "za 5 zapsaných dní".
- `fat` with the diet on is the upper estimate against the limit of a day, without it the
  likely fat against the target.
- `energy` and `fat` are `null` when fewer than 3 days count or there is nothing to compare with. One or
  two say nothing about a week: then say only that they are too few.
- `low_days`: how many days in a row up to `to` had far too little energy, `0` when fewer than
  3. Here every day with something written counts, also one with a single meal. Days with nothing
  written, and those that have too little only because an entry has no values yet, are skipped:
  they neither count nor end the row. Either something was not written or the user eats too
  little: ask kindly, never praise it. When it is not `0`, show it instead of the balance.
- `low_under`: under how many kcal a day is far too little: two thirds of what the user needs to
  keep the weight, never under 800. A target set by hand does not lower it; it is only used when
  the profile does not tell the need. `800` without both.
- `eat_more`: what to advise next to `low_days`, `null` without them. After "Možná se jen něco nezapsalo." say with
  - `any`: "Jestli ne, klidně si dopřej víc, jídla má být dost." The notice would hold by the complete days alone, so
    it is known to be little.
  - `lean`: "Jestli ne, je to málo. Přidej něco netučného." So it is, but one of the 7 days, or today so far, is over
    the limit of fat (with the diet). Too much fat never takes the advice away.
  - `unsure`: "Jestli ne, je to málo." and no advice: of a day with only a dinner nobody knows whether it was little.

### A quarter by weeks

```json
{ "from": "2025-12-29", "to": "2026-03-29",
  "all": { "from": "2025-12-29", "to": "2026-03-29", "days": 91, "written": 74, "complete": 62, "enough": true, "over": 9,
           "average": { "kcal": 1790, "protein": 78, "carbs": 215, "fat": 36, "fat_high": 44, "fiber": 19 },
           "total": { "kcal": 110980, "protein": 4836, "carbs": 13330, "fat": 2232, "fat_high": 2728, "fiber": 1178 },
           "details": { "saturated_fat": 12.5, "sugars": 61, "salt": 5.2, "days": { "saturated_fat": 20, "sugars": 20, "salt": 21 } },
           "energy_from": { "fat": 18, "fat_high": 22, "carbs": 48, "protein": 17, "rest": 17 } },
  "weeks": [{ "from": "2025-12-29", "to": "2026-01-04", "days": 7, "written": 2, "complete": 0, "enough": false, "over": 1, "average": null, "total": null, "details": {}, "energy_from": null }],
  "fat_sources": [], "target": null, "fat_limit": 50 }
```

- `to` is the asked day, at the latest today. `weeks` are always 13, from the earliest one, 7 days each
  and up to the day of the week of `to`: not weeks of the calendar. Those with nothing written are there too.
- `all` and each of `weeks` say the same as `all` of `/statistics`; the last week has a day less in `days`
  when it ends today. `all.average` is of days, not of the averages of weeks.
- `fat_sources`, `target` and `fat_limit` as in `/statistics`.

### What to eat now

`GET /suggestions`, with `?meal=dinner` for another kind of meal than the present time says:

```json
{ "meal": "dinner", "left": { "fat": 18.5, "kcal": 620, "meal_fat": 12 }, "missing": 0,
  "suggestions": [
    { "meal_id": 5, "entry_id": 12, "title": "Kuře s rýží", "totals": {}, "flags": [],
      "verdict": { "level": "ok", "reason": "Nejvýš 8 g tuku.", "causes": [], "portion": null },
      "after": { "fat": 10.5, "kcal": 185 },
      "why": { "count": 4, "at_this_meal": 3, "last": "2026-02-26", "troubles": 0 } }],
  "left_out": { "fat": 1, "meal_fat": 2, "energy": 1, "today": 2, "troubles": 1, "unknown": 0,
                "examples": [{ "title": "Smažený sýr", "fat_high": 38, "why": "fat" }] } }
```

- At most 5, the best first, from own meals and from what was eaten at least twice in the last
  90 days up to the last entry. Without the model, so the same question has the same answer.
- Each fits the energy that is left (with a target) and, with the diet on, by the upper estimate
  the rest of the fat of today and of that meal (the same one as `diet.meal_so_far` of a query,
  only of the kind that is asked for): `verdict.portion` is always `null` (see an entry,
  also for food with next to no fat). Never what was eaten today.
- Only what the user eats at that kind of meal (lunch and dinner count as one, all snacks too) or
  an own meal that was not eaten in that time. No two have the same main item.
- `totals` of a recipe are those of one portion.
- `meal_id`: write it with `POST /meals/{id}/eat`. When it is `null`, copy the entry:
  `POST /entries/{entry_id}/copy`. `entry_id` is the last time, `null` for a meal never eaten.
- `why` is what the order comes from: without troubles first, then by the verdict, not eaten
  yesterday, usual at this very meal, often eaten. What was before a trouble half of the times
  or more is left out.
- `missing`: how many entries of today have no values yet. What is `left` is then less than shown
  and nothing here can be relied on: say "Dnes ještě u N jídel neznám hodnoty, zbývá míň."
- `left_out`: how many were left out and why, for an empty list. `unknown` have an ingredient of unknown
  values, so nobody can say that they fit. `fat` have more of it than is left
  of the day, `meal_fat` only more than the limit of a meal allows: say that one, the fat that is
  left of the day does not explain it. `examples`: at most 3 of those left out for `fat`, `meal_fat` or
  `energy` (`why`), the most often eaten first; `fat_high` is of the whole portion.
- `left.meal_fat`: what is left of the limit of this meal, whatever is left of the day; `null` with the diet off.

### The last finished week

`GET /summary`, with `?date=` as of an earlier day. Always from Monday to Sunday:

```json
{ "from": "2026-02-23", "to": "2026-03-01", "written": 7, "complete": 7, "enough": true, "low": 0, "too_little": false, "eat_more": null,
  "fat": { "limit": 50, "days": 4, "average": 47.5, "partly_over": 0 },
  "energy": { "target": 1800, "days": 5, "average": 1790, "partly_over": 0 },
  "weight": { "trend": 64.9, "per_week": -0.3 },
  "fat_sources": [{ "title": "Smažený sýr", "fat": 31, "fat_high": 38, "count": 1, "incomplete": false,
                    "entry": { "id": 31, "date": "2026-02-26" } }],
  "change": { "fat": -4.5, "energy": -60 },
  "swap": { "meal": "dinner", "from": { "entry_id": 31, "title": "Smažený sýr", "fat": 38, "kcal": 780 },
            "to": { "entry_id": 12, "title": "Kuře s rýží", "fat": 8, "kcal": 535 }, "saves": 30 } }
```

- `written`: days with an entry, `complete`: days that count (as in the last 7 days). `days` are
  complete days within: fat at most `limit`, energy at most 5 % over `target` and not far too
  little (those are `low`). Say "4 ze 7 zapsaných dní".
- `fat` is the upper estimate against the limit of a day with the diet, else the likely fat
  against the target. `average` is of the complete days. `partly_over`: days that are not complete, but over
  it already; with any the fat did not go well, so praise nothing about it, `change` neither. That of `energy` is the same for its target. Both parts are `null` without a complete
  day or without anything to compare with.
- `low`: complete days under `low_under`, `too_little`: whether to say that so little is written. Both
  come also without a target, when `energy` is `null`. While either says something, praise nothing,
  not the fat either. `too_little` is `true` with `low` of 3 or more, in a row
  or not, and when the notice about too little food (`low_days` of the last 7 days) held on a day of
  the week. That one also counts days that are not complete or are before the week, so `low` may be
  0 to 2 then: do not say the number under 3. `GET /energy` never proposes less while it is `true`.
  - `true`: "V týdnu je zapsaného hodně málo jídla. Možná se jen něco nezapsalo." and the
    sentence of `eat_more`, as in the last 7 days. The days since that week count as well: complete ones with
    too little food help to know that it was little, and with one over the limit of fat it is `lean`.
  - `false` and `low` 1 or 2: no advice, only "2 dny mají zapsaného hodně málo jídla, možná se něco
    nezapsalo."
  - When `low_days` of the last 7 days stands next to it, say what may be missing and the advice only once,
    with the stronger `eat_more` of the two: `lean`, then `any`, then `unsure`.
- `enough`: at least 3 complete days. Without them say that there is little to tell; `change`
  and `swap` are `null` then.
- `weight`: the trend on the last weighing of the week, `null` without one; `per_week` as in the
  trend.
- `change`: the averages less those of the week before. `null` unless both weeks have at least 3
  complete days and all their written days are complete: the rest of an unfinished day could turn it
  round. Say nothing about a change then.
- `swap`: the meal that brought the most fat and one of the same kind that the user ate in the
  last 90 days, with at most 60 % of the fat, at least 5 g less, a similar amount of energy (half
  to 120 %), no troubles and, with the diet on, within the limit of a meal and its flags. When
  there is nothing for the fattest meal, it is about the next one. `null` when there is none. An offer, not a rule.

### Fiber, protein and regular meals

`GET /nourishment?from=&to=`: what there should be enough of, only numbers of whole days. With tens of
thousands of different foods in the period it is a `422`, as
[what repeats before troubles](#what-repeats-before-troubles).

```json
{ "from": "2026-02-23", "to": "2026-03-01", "days": 6, "enough": true,
  "fiber": { "average": 18.5, "target": 29, "maybe_missing": 2,
             "sources": [{ "title": "Ovesná kaše", "fiber": 24, "count": 3, "entry": { "id": 12, "date": "2026-02-26" } }] },
  "protein": { "average": 84, "target": 111 },
  "breakfast": { "days": 4 },
  "night": { "usual_hours": 12.5, "counted": 5, "over_12": 3 },
  "pause": { "hours": 7.5, "date": "2026-02-25", "from": "12:10", "to": "19:40" },
  "too_little": false,
  "idea": { "meal_id": 5, "entry_id": 12, "title": "Ovesná kaše s malinami", "fiber": 9, "fat_high": 6 },
  "variety": {} }
```

- Everything is of the `days` complete ones (as in the last 7 days), so never of today. `enough`: at
  least 3 of them. Without it `average`, `night`, `pause` and `idea` are `null`: say that
  more whole days are needed, not that there is little of anything.
- `target` is that of the profile, `null` without one: then say only the average.
- **Unknown fiber is not zero.** The law does not ask for it on a package, so products come without it and it
  is stored as 0. `maybe_missing` is how many different products from packages or among own foods have no
  fiber, unless Open Food Facts says that it really is zero. It can hide only where there is room: at most
  the grams that are not fat, carbohydrates or protein. When all such foods of a day can hide less than 1 g together,
  its sum is exact and none of them counts, as with a spoon of oil. When it is not 0 the average is only the least there was: say "aspoň 19 g" and
  why. What was written by hand without fiber looks the same as an estimate of zero and is not in this number.
- `sources`: at most 5 titles with the most fiber, `entry` is the one with the most of it.
- Meals here are all entries with some energy, so a glass of water neither is a breakfast nor ends a night.
  `breakfast.days`: complete days with an entry of the kind `breakfast`; a morning snack is none, the breakfast
  may be forgotten. Say "zapsaná": the others may only not be written.
- `night`: hours from a dinner or a late snack to the first meal of the next day, only when that is a
  `breakfast` and both days are complete; any other night is not counted at all. So neither a day without entries nor a
  dinner or a breakfast that nobody wrote down makes a long night. A late snack until 4:00 belongs to
  the evening before. `usual_hours` is the median of the `counted` nights, so that one journey over
  time zones or the change of time does not move it; `null` with fewer than 3 nights. `over_12`: how
  many were longer than 12 hours. It is a number, never a warning, and a long night is no success.
- `pause`: the longest time between two meals of one day, only of days with all three main meals. `null` when there
  is none, or when it is over 8 hours: that is rather the sleep of who works at night, or something not written.
  All these times are what is written: say "podle časů v zápisu".
- `too_little`: a notice about too little food holds now (`low_days` of the last 7 days, `too_little` of the
  last finished week) or held on a day of the period, with a row of low days that may have begun before it. Say nothing about the night then; `idea` is `null`.
- `idea`: at most one, `null` when there is none. Only when fiber is under 80 % of the target on average and
  nothing is `maybe_missing`: otherwise nobody knows that it is little. From own meals and from what
  was eaten at least twice in 90 days: at least 5 g of fiber, never before a trouble in the whole diary, nothing bloating,
  unknown or incomplete, also not the last time it was eaten, not what brought the most fat in the period. With the diet at most a half of the limit
  of a meal by the upper estimate and no flags at all. The most fiber first, then less fat; the same
  diary gives the same idea. Write it like a suggestion, with `meal_id` or `entry_id`. Next to it say to
  add fiber slowly and to drink (sources in the requirements, L12).
- `variety`: see [how varied the food was](#how-varied-the-food-was).

### How varied the food was

`variety` in the answer of `GET /nourishment`, about the same complete days:

```json
{ "days": 14, "enough": true,
  "groups": [{ "group": "vegetables", "days": 13 }, { "group": "fish", "days": 0 }],
  "plants": 17, "unknown_share": 0.08, "unclear": false,
  "says": "without", "group": "fish",
  "repeated": { "food": "kuře", "days": 9 },
  "idea": { "meal_id": 5, "entry_id": 12, "title": "Treska s bramborem", "fat_high": 6 } }
```

- `enough`: at least 5 complete days. Without it all but `days` and `enough` is `null`.
- `groups`: always all nine in this order: `vegetables`, `fruit`, `legumes`, `nuts` (with seeds), `dairy`, `eggs`,
  `fish`, `meat`, `sides` (with bread). `days`: on how many of them the items of the group had together at least 15 g. A
  mixed item counts with all its grams in each of its groups.
- The groups come from the **names of the items**, not from the title of the meal, by the words of
  `src/food_groups.txt`; no model is asked. "A nebo B" is only A, "A bez B" is only A. Butter, cream, oil, juice and other
  drinks, sweets, cakes, chips and the added fat are in none, whatever they are made of: "Jahodový koláč" is no fruit.
  Words of a shape or a preparation ("řízek", "steak", "uzený") are meat only when the name says nothing more exact, and
  substitutes ("veganský sýr") are not what they replace.
- `plants`: how many different vegetables, fruit, legumes, nuts and seeds. A general word ("zelenina") is none. Only a
  number, there is no goal for it.
- `unknown_share`: the part of the energy, 0 to 1, in items whose names tell no group. `unclear`: it is over a
  quarter. Then `says` and `repeated` are `null`: say that the names do not tell, not that anything is missing.
- `repeated`: from 10 days on the meat, fish, eggs, legumes or side dish (never bread) that was
  for lunch or dinner, at least 15 g of it, on more than a half of the days; only the most frequent one.
- `says`: the one thing to say, the first of these that holds, else `null`; always `null` with `too_little`:
  - `varied`: at least 7 groups, vegetables and fruit among them, 5 groups a day on average, vegetables or fruit on
    5 days of 7, and nothing `repeated`.
  - `without`: `group` was not there at all: vegetables or fruit from 10 days on, fish or legumes from 14, in
    this order, no other group ever. A trace under 15 g, a day that is not whole or a name that only mentions it (a cake,
    a juice, "nebo ryba") is enough not to say it. Not a group that a name in a meal before a trouble mentions, in the
    whole diary, nor legumes with the diet. When a name in such a meal does not tell what it was ("Omáčka"), no group is
    said to be missing. **It is about the records, never about the person**: a fish that the model did not see is missing too. Say "není
    v zápisech" and what to do when it was eaten.
  - `repeated`.
- `idea`: at most one, only with `without` and only when `idea` about fiber is `null`: the leanest own meal, or one
  eaten at least twice in 90 days, that has at least 15 g of the group in a portion. What may be advised is the same as
  for fiber, but for the 5 g of it, and it has no food that was in a meal before a trouble.
- The thresholds are our choice, no recommendation of an authority (requirements, L16). Show no mark, colour or goal.

### Report for a doctor

`GET /report?from=&to=` has all of a printed page in one answer:

```json
{ "from": "2026-01-01", "to": "2026-03-01",
  "diary": { "days": 60, "written": 52, "complete": 47, "missing": 2, "from_packages": true },
  "limits": { "meal": 15, "day": 50 }, "target": {},
  "fat": { "limit": 50, "over": 9, "partly_over": 1, "average": 44.5,
           "days": [{ "date": "2026-01-01", "fat": 38, "fat_high": 47, "kcal": 1750, "finished": true, "complete": true, "low": false }] },
  "nourishment": {},
  "weight": { "points": [{ "date": "2026-01-01", "kg": 65.4, "trend": 64.91 }], "change": -1.8 },
  "waist": [{ "date": "2026-01-10", "cm": 82.5, "revision": 1 }],
  "troubles": [{ "id": 4, "entry_id": null, "date": "2026-02-03", "time": "21:00", "strength": 2, "hours": null, "note": "",
                 "meals": [{ "entry_id": 31, "date": "2026-02-03", "time": "18:30", "title": "Smažený sýr", "fat": 31, "fat_high": 38, "flags": ["fried"], "doubted": false, "incomplete": false }] }],
  "patterns": {},
  "fattiest": [{ "entry_id": 31, "date": "2026-02-03", "time": "18:30", "title": "Smažený sýr", "fat": 31, "fat_high": 38, "flags": ["fried"], "doubted": false, "incomplete": false, "trouble": false }] }
```

- `diary`: the days of the period, those with an entry, the complete ones and the entries without
  values. Say it in the summary at the top: the rest is only as good as the diary. `from_packages`: some values
  are of products found by a barcode, so say that not all are estimates.
- `limits` are `null` with the diet off; `fat.limit`, `over` and `average` are then about the fat
  of the target and the likely fat. `over` and `average` count complete days only (as in
  the last 7 days, so never today). `partly_over` are the days that are not complete, but over
  it already by what is written: say them too. Today is among `fat.days` and in `diary.written`, with
  `finished` and `complete` = `false`. `low`: a complete day under `low_under` of the profile at the
  end of the period. It is in the averages, but something is likely missing, so mark it as well:
  "Velmi málo energie, možná není zapsané všechno." `average` is
  `null` without one, `fat.limit` and `over` when there is nothing to compare with.
- `nourishment` is that of `GET /nourishment` for the same period, without `too_little`, `idea` and `variety`; its
  `days` are always `diary.complete`.
- `weight.change`: from the first trend of the period to the last one, `null` with fewer than two
  weights.
- `waist`: as in `/waists`. When it is `[]`, leave its heading out.
- `troubles` from the earliest, at most 200 (`patterns.troubles` is the number of all), with the
  marked meal or, without one, the meals of the 6 hours before (at most 10).
- `doubted` of a meal: the fat of a product in it may be a mistake. `fat` is then what is written down
  and `fat_high` what it could be: "0 g, možná až 16 g", never only the upper one.
- `patterns` as above for the same period. `fattiest`: at most 10 entries with
  the most fat, and only fatty ones: over a half of the limit of a meal by the upper estimate, with
  the diet off over 15 g of the likely fat. When it is `[]`, leave the heading out as well.

`/recent` has up to 30 different items and meals of the last 90 days up to the last entry, those
eaten most often first:

```json
{ "items": [{ "name": "rýže", "grams": 180, "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1,
              "flags": [], "count": 4 }],
  "meals": [{ "entry_id": 12, "date": "2026-03-01", "title": "Kuře s rýží", "kcal": 435, "fat": 6, "fat_high": 8, "incomplete": false, "portion": 1,
              "photo": { "id": 7, "version": "0a1b2c3d4e5f6071", "large": false }, "count": 3,
              "kinds": { "lunch": 2, "dinner": 1 }, "usual_at": [] }] }
```

Meals of nearly the same title ("rohlík", "2 rohlíky") are one, as it was the last time; `photo` is
`null` when that entry has none. `portion` is that of the entry, `kcal`, `fat` and `fat_high` belong to it. `kinds`: how many times it was eaten at which kind of meal.
`usual_at`: the kinds of meal at which it was eaten at least 4 times in the last 30 days up to today, none when
troubles came after at least a half of all the times: there it may be offered to be written with one tap. The
person still has to tap, and with something unknown in it or with more fat than is left sees the verdict first.

An `item` has the values it was eaten with the last time, by the day and time of the meal, not by
when it was written. Two names that differ only in case or accents are two items.

An item can be put into `items` of a new entry as it is, with its `flags`. A meal is
written again with `POST /entries/{entry_id}/copy`, which keeps its flags.

`/eaten` has the same shape for looking for something by its name: up to 2000 different items and 2000 meals of the last 366
days up to the last entry, each as it was the last time; `whole` is `false` when there are more and only the most often
eaten ones are here. It may have hundreds of kB, so ask only when somebody looks for something, not to show a list, and
send its `revision` as `known` the next time: the answer is `204` while nothing has changed. Before an item from an older
answer is written, ask for it with `/eaten/item`: it may have been corrected since. Nothing deleted is there, nor an entry whose estimate failed.

## Profile, weights, own foods

```json
{ "revision": 1, "weight_kg": 65, "may_lose": true,
  "target": { "kcal": 1610, "protein": 91, "carbs": 190, "fat": 54, "fiber": 25,
              "bounds": { "kcal": null, "protein": null, "carbs": null, "fat": null, "fiber": null } },
  "profile": { "height_cm": 170, "birth_year": 1990, "sex": "female", "activity": "light", "goal": "lose",
               "pace": 0.25, "target_weight_kg": 60, "adjustment_kcal": 0,
               "manual": { "kcal": null, "protein": null, "carbs": null, "fat": null, "fiber": null },
               "hand_cm": null, "diet": { "enabled": false, "limits": { "meal": 15, "day": 50 } } } }
```

- `sex`: `female`, `male`. `activity`: `sedentary`, `light`, `moderate`, `high`,
  `very_high`. `goal`: `lose`, `keep`, `gain`. These and the numbers may be `null`.
- `pace`: kg a week for the goal `lose`, `0.25` (also when missing) or `0.5`, nothing else.
  A kilogram stands for 7700 kcal, so these are 275 and 550 kcal a day less.
- `target_weight_kg` may be `null`. It needs a height and a BMI of at least 18.5, else `422`
  with a kind message that says the lowest weight. With `lose` it may not be over the present
  weight and with `gain` not under it: `422` "Cílová váha je vyšší než současná, …", judged when
  the goal or this value is changed, and only by a weight of the last 28 days. A weight that crosses it later is fine, `reached` says so.
- `may_lose`: `false` when the trend is at the lowest healthy weight (BMI 18.5) or under it, by a weight of the last 28
  days. Do not offer `lose` then: as a new goal it is refused with a kind `422`. Who has it already may keep it.
- `birth_year`: not in the future and an age of at most 120, else `422`.
- `adjustment_kcal`: how much the real need differs from the computed one, -1000 to 1000. Set by
  accepting a proposal (below); offer only to put it back to `0`. The server puts it there when
  the `activity` changes. It has no effect with a manual energy. Whatever the goal is, a negative
  one does not count for a minor and under BMI 18.5, and only in part in the last kilogram above
  it: a small need from a diary with holes must not take from these people.
- The target needs sex, height, birth year, activity, goal and a weight; each value of
  `manual` replaces the computed one. `weight_kg` is the last weight, saved through
  `/weights`; the target follows from the trend, so one weight hardly moves it.
- `manual.kcal` under the lowest safe energy (see `bounds`) is refused for the goal `lose` with
  a kind `422` that says the lowest number. With another goal it is allowed and marked by
  `under_minimum`, as is one that was stored by an older version: that one also stays when the
  rest of the profile is changed.
- The other values of `manual` have bounds too, in g a day:

  | Value | Least | Most |
  |---|---|---|
  | `protein` | 0.8 g per kg of weight (of that at BMI 25 when it is higher), 40 without a filled in profile | 250 |
  | `carbs` | 50 | 1000 |
  | `fat` | 40, or the diet's limit of a day when that is lower | 300 |
  | `fiber` | 15 | 70 |

  Under the least is as with the energy: refused with `lose`, else allowed and marked by
  `under_minimum`. Over the most is refused with every goal. What was stored before stays with
  `under_minimum` or `over_maximum` as long as neither it nor the goal is changed. The `422` starts
  with what it is about: "Tak málo tuku …", "Tolik vlákniny …" (`energie`, `bílkovin`,
  `sacharidů`, `tuku`, `vlákniny`).
- When losing, less is taken off in the last kilogram above the target weight, and nothing at it
  or under it. The same holds for the weight of BMI 18.5, and for what `gain` adds.
- `target.bounds`: what kept a computed value from being what the goal alone would give, so
  that the page can explain it; `null` when nothing did or the value is manual (except for
  `under_minimum` and `over_maximum`, which every value can have: warn).
  - `kcal`: `floor` (never under 1200 kcal for women, 1500 for men), `resting` (never under
    what the body needs at rest), `too_little` (`lose` never sets less than 1.15 times
    `low_under`, in whole tens: with less, one would soon read that they eat too little; it holds
    also when the real need is small): losing is then slower than the pace. Say with `too_little`:
    "Níž by to bylo blízko tomu, co je na den hodně málo. Hubnutí proto půjde pomaleji než zvolené
    tempo." `target_weight` (less or
    nothing is taken off or added, because the trend is less than a kilogram from the target
    weight, at it, or past it), `underweight` (the same less than a kilogram above BMI 18.5),
    `under_healthy` (losing with a BMI under 18.5: nothing is taken off; it comes before all others
    but `minor`. Say "Váha je pod zdravým rozmezím, proto se nic neubírá. Nejlíp ti s tím poradí
    lékař."), `minor` (nothing is taken off up to the year of the 18th birthday). With every goal
    `underweight`, `under_healthy` and `minor` also say that a negative `adjustment_kcal` does not
    count, or not all of it.
    `under_minimum`: the manual value is under the higher of `floor` and `resting` (losing as a
    `minor` or `under_healthy`: under the need, the usual or the real one, whichever is higher):
    warn, a doctor should know about it. What the app computes is never under it. `too_little` does not limit what is set by hand.
  - `protein`: `reference_weight` when losing with a BMI over 25: it follows from the weight
    that BMI 25 gives, not from all of it.
  - `fat`: `diet` (the limit of a day), `minimum` (never under 40 g, except for the diet).
- When losing, protein is 1.4 g per kg of weight, at least a fifth of the energy, and fiber at
  least 25 g.
- `hand_cm`: from the wrist to the tip of the middle finger, 10 to 30.

| Request | Body | Answer |
|---|---|---|
| `GET /profile` | | as above, `revision` 0 when nothing was saved |
| `PUT /profile` | `{revision, profile}`, the whole profile | as above |
| `GET /weights?from=&to=` | | `[{date, kg}]` |
| `GET /weights/trend?from=&to=` | | see below, at most 366 days |
| `PUT /weights/{date}` | `{kg, sure?, known?}`, one a day | `204`; `409` with `code`: `weight_changed` or `unusual_weight`, see below |
| `DELETE /weights/{date}` | none or `{known?}`, nothing else in it | `204`, also when there is none; `409` with `code: "weight_changed"` |
| `GET /foods` | | `[Food]` by name |
| `POST /foods` | `{name, per_100: Values, unit?, flags?, codes?}` | `Food`; `409` when the name exists, or a code belongs to another own food |
| `PUT /foods/{id}` | `{revision, name, per_100, unit?, flags?, codes?}` | `Food`; entries keep their values; missing `unit` and `codes` stay as they were |
| `DELETE /foods/{id}` | | `204` |

A weight far from the others (over 4 % and 3 kg from the trend, and a kilogram more for each
week since the nearest weight, at most 20 %) is not stored at once: `409` with
`{ "message": "180 kg je o 100 kg víc než obvykle. Je to správně?", "code": "unusual_weight" }`. Nothing
changes until the same request comes with `sure: true`. A `409` without `code` does not happen
here.

`known` is the kg that the page knew for that day when the user decided, `null` for none. It keeps
an old request that arrives late from replacing or deleting a newer weight:

- When something else is stored, nothing is written and the answer is `409` with the stored weight,
  `null` when it was deleted: `{ "message": "Pro ten den je mezitím uložená jiná váha, 79,5 kg.",
  "code": "weight_changed", "stored": 79.5 }`. To go on, let the user decide and send that as `known`.
- When the day already has the `kg` that is sent (or no weight, for a delete), it is `204` without
  any question: a request without an answer can be repeated as it was.
- Weights are compared as they are stored, in tenths of a kilogram.
- `weight_changed` comes before `unusual_weight`. Send the same `known` with `sure: true`: the
  weight may change also while the user reads the question.
- Without `known` the last request wins, whatever is stored.

`Food` = `{id, revision, name, per_100: {kcal, protein, carbs, fat, fat_high, fiber, saturated_fat, sugars, salt},
unit, codes, flags}`. `flags` is `null` until the user says which apply (`[]`: none); a food saved
from its package starts with `null`. `unit`: `per_100` is in 100 `g` or in 100 `ml`. `codes`: the
barcodes it is found by, at most 20; sent, they replace all it had. A code is checked as in
[Barcodes](#barcodes), `422` for a wrong one and for one that a shop printed itself. The last three of `per_100` are
`null` when unknown, with the same bounds as in an entry. Not sent in a `PUT`, they stay while the food is the same: neither its name nor its values in 100 g are another.

### Trend of the weight

```json
{ "points": [{ "date": "2026-03-01", "kg": 65.4, "trend": 64.91 }],
  "now": { "trend": 64.91, "per_week": -0.31 },
  "goal": { "kg": 60, "estimate": { "from": "2026-05-24", "to": "2026-08-10" }, "earliest": null, "reason": null } }
```

- `points`: the days of the period with a weight. `trend` is the smoothed weight: a line
  through the weights of the 28 days up to that day, taken at that day. Missing days do not
  matter, draw it as a line between the points.
- `now` is the trend at the last weight up to today, whatever the period is, `null` without
  one in the last 28 days. `per_week` is the change in kg, `null` with too few weights.
- `goal`: `null` without a target weight and with the goal `keep`. `estimate` is the range of days when the trend
  reaches it if it goes on like this, from the weights of the last 56 days. It is wide on
  purpose: in simulations with water that comes and goes for days it held in at least 7 cases
  of 10. Say "asi" and rather months than days. `per_week` comes much earlier: show it until
  there is an estimate. Else it is `null` and `reason` = `{code, message}` says why, the
  message is Czech:

| Code | Meaning |
|---|---|
| `reached` | the trend is there already |
| `few_data` | at least 6 weights are needed in the last 56 days, the first and the last at least 42 days apart |
| `other_way` | the trend goes away from it or stands still |
| `unclear` | it goes there, but so unevenly that it may as well stand still |
| `not_before` | the likely day is within two years, but it may be later: only the near end is known, it is in `earliest` (else `null`). `message`: "Na 63 kg to při stejném tempu vychází nejdřív asi na duben 2027, přesněji to zatím nejde říct." |
| `too_far` | at the likely pace later than in two years |

### Keeping the weight

`GET /keeping` says what there is to say about a weight that was reached. Each part may be `null`, and mostly all are:

```json
{ "offer": { "reached": 60, "kg": 60, "kcal": 1890, "present": 1860 },
  "kept": { "kg": 60, "since": "2026-05-01" },
  "away": { "by": 1.6, "trend": 61.6, "date": "2026-07-20", "advice": "lose_slowly" } }
```

- `offer`: the trend has reached the target weight (`reached`) with the goal `lose` or `gain`. `kg` is what would be kept:
  the target weight, or the present one when that is more than 1.5 kg past it, never one under BMI 18.5. `kcal` is the
  target of energy after a yes, `present` the one now, both `null` without a target. Offer it with one tap.
- `kept`: from the day when `keep` became the goal, by the offer or in the profile, as long as it is. `null` when nobody
  knew the weight then, and for profiles that had the goal before this was known.
- With `kept` the target of energy is what the kept weight needs, not the present one: more weight never gives more food.
  It takes off at most what the pace of 0.25 kg a week does, adds at most 300 kcal, and all the bounds of `target` hold.
- `away`: the trend is more than 1.5 kg from it, `by` is negative when it is lower. Say it calmly, with only the one thing to
  do in `advice`: `lose_slowly`, `eat_more`, or `doctor` when the weight is under the healthy range. It stays until the
  page sends its `date` to `/keeping/told`, then it is quiet until the trend was at most 1 kg away and left again.
- A trend counts here from three weights over at least a week in the last 28 days, so that one day full of water says
  nothing. Up to the year of the 18th birthday there is neither an offer nor `away`.

| Request | Body | Answer |
|---|---|---|
| `POST /keeping/accept` | `{revision, kg}`, the revision of the profile and `offer.kg` | the profile, its goal is `keep`; `409` when the offer or the profile is another one by now |
| `POST /keeping/refuse` | `{reached}` | `204`; with this target weight it is never offered again |
| `POST /keeping/told` | `{date}`, that of `away` | `204`, also when it came late or twice |

### Waist

`GET /waists?from=&to=`, at most 366 days:

```json
{ "points": [{ "date": "2026-03-01", "cm": 82.5, "revision": 1 }], "ratio": { "share": 0.49, "half": 85 } }
```

- One a day, 40 to 250 cm in tenths. `revision` grows with each change of that day.
- `ratio`: the last one of the period next to the height, `share` of it and `half` of the height in cm. `null` when it would tell
  nothing: without a height, a year of birth or a weight, up to the year of the 18th birthday, under BMI 18.5 and from BMI 35 up.
  "Under a half of the height" is a British recommendation (NICE). Never a judgement: say the same whatever the number is,
  without a colour. Never ask anybody to measure.

| Request | Body | Answer |
|---|---|---|
| `PUT /waists/{date}` | `{cm, sure?, known?}` | `204`; `409` with `code`: `waist_changed` and `stored`, or `unusual_waist` |
| `DELETE /waists/{date}` | none or `{known?}` | `204`, also when there is none; `409` as above |

`known` and `stored` work as with a [weight](#profile-weights-own-foods), in cm, and so does `unusual_waist`: more than 10 cm
from the last one before that day is stored only with `sure: true`, after asking with the `message`.

### Energy by what really happens

After some weeks the diary and the weight tell how much the user really needs. `GET /energy`:

```json
{ "proposal": { "kcal": 1740, "present": 1610, "need": 2010, "eaten": 1650, "per_week": -0.33, "wanted": 1740, "bound": null, "still": false },
  "reason": null,
  "data": { "days": 54, "complete": 45, "weights": 15, "needed": { "days": 21, "complete": 14, "weights": 6 } } }
```

- `eaten`: the average of the complete days between the first and the last weighing, in the last 56
  finished ones, `per_week`: the change
  of the trend, `need`: what would keep the weight, in the way this user writes things down.
  `kcal` is the proposed target, exactly what accepting gives.
- **`need` and `kcal` are two different things**: `kcal` is the `need` less the pace (or with what
  `gain` adds), when `bound` is `null`. Else `bound` says why it is not:
  - `step`: the target moves at most 150 kcal at once, and most proposals are such. `wanted` is
    where it leads in the end. `kcal` may then be as much as the `need` or more, so losing does not
    follow from it yet. Say both: "Aby váha zůstala stejná, potřebuješ podle zápisů asi 1 650 kcal.
    Cíl by proto měl být asi 1 470 kcal, najednou se ale mění nejvýš o 150."
  - `floor`, `resting`: less is not safe, losing is slower than the pace. `target_weight`,
    `underweight`, `under_healthy`, `minor`: as in `target.bounds`.
  - `too_little`: less would be too near to `low_under`. `wanted` is never under it either: "Níž cíl
    nejde, bylo by to málo."
  - `still`: `true` when the user wants to lose, `bound` is the lowest target that there is (`floor`,
    `resting`, `too_little`) and `kcal` is less than 150 under the `need`. Then do not say that
    losing is slower: "Při současném pohybu se váha nejspíš skoro nezmění, pomůže spíš víc pohybu
    než míň jídla."
  Never call `kcal` what keeps the weight; that is only `need`. Without `step` `wanted` = `kcal`.
- It comes only on a clear signal, so for most people never or a few times a year.
- Less than now is never proposed
  - to minors, under or near the lowest healthy weight,
  - when the weight already goes down as wanted or faster,
  - when the notice about too little food (`low_days` of the last 7 days) holds, or held on any of
    the days that it is computed from: the page never says both,
  - when it follows only from days under `low_under`. They are more likely holes in the diary than
    a small need. Less must come out also without them, and then the numbers are without them,
  - when the `need` would be under `floor` or `resting`: nobody lives on so little, something is
    not written,
  - when `too_little` of the summary of the last finished week is `true`,
  - near `low_under`: under 1.15 times as much, in whole tens. Food differs from day to day, so who
    kept to a target just above it would soon read that they eat too little. The step is smaller
    then, or there is none.
- More may be proposed any time. Small days count there: who really eats little on some days would
  otherwise seem to need more than they do.
- The warning of too little food follows the computed need whatever was accepted.
- Nothing changes until the user confirms. Show both numbers.
- `data`: complete days at most 4 days apart, the last of them at most 4 days ago, after the last
  accepted proposal and the last change of `activity`, and of them only those between the first
  and the last weighing. `days` is how far apart these two are, at least 21; at least 14 days must
  be complete (and two of three) and there must be at least 6 weights.

`proposal` is `null` when `reason` = `{code, message}` says why, in Czech:

```json
{ "code": "not_sure", "message": "Ze zápisů a váhy to zatím nejde říct jistě.", "days": 14, "over": { "eaten": 2200, "target": 1610 } }
```

| Code | Meaning |
|---|---|
| `no_profile` | sex, height, year of birth, activity, goal or a weight is missing |
| `few_data` | see `data` |
| `not_sure` | the target may be right or not, nobody can tell yet: never say that it fits. `days`: for so many more days of writing and weighing the answer gets surer (up to 8 weeks), missing when it is about as sure as it can be. No promise that it will be clear then |
| `unclear` | not even 8 weeks help, the weight jumps too much |
| `fits` | the right target is within about 250 kcal of the present one, also with the likely error |
| `lowest` | the user wants to lose, but the target cannot go lower (`floor`, `resting`, `too_little`): it is near the need, so the weight hardly changes, or the diary asks for less. Never say that it fits. Show the `message`, also on the page of the goal instead of "Hubnutí proto půjde pomaleji", see below |
| `not_less` | there is no proposal, for a reason above; show only the message |
| `waiting` | one was refused or accepted in the last 21 days; `until` in `reason` has the day |

For `not_sure` say: "Zatím to nejde říct jistě. Čím déle budeš zapisovat a vážit se, tím jistější
odpověď bude, nejlepší po osmi týdnech, tedy asi za 14 dní." Without `days` only: "Zatím to nejde říct
jistě."

`message` of `lowest` is one of these; the advice on movement is missing near the lowest healthy weight:

- "Níž už cíl jít nemůže, jídla by bylo málo. Při současném pohybu se váha nejspíš skoro nezmění,
  pomůže spíš víc pohybu než míň jídla. Zkontroluj i velikost porcí v zápisech." The target is less than 150 kcal under the need.
- "Níž už cíl jít nemůže, jídla by bylo málo. Hubnutí proto půjde pomaleji, pomůže spíš víc pohybu
  než míň jídla. Zkontroluj i velikost porcí v zápisech." It is more, but the diary clearly asks
  for less. Who writes every portion too small looks the same as one with a small need.
- "Buď v zápisech něco chybí, nebo už cíl níž jít nemůže a pomůže spíš víc pohybu než míň jídla."
  The need may look small only because of days under `low_under`.

`over` = `{eaten, target}` comes with `not_sure`, `unclear`, `fits` and `lowest` when the average of the counted
days is more than 5 % over the present target; missing otherwise, and when the notice about too little
food held in that time or `too_little` of the last summary is `true`. It is only what is written, no fault: "Podle zápisů jíš v průměru 2 200 kcal
na den, cíl je 1 610."

| Request | Body | Answer |
|---|---|---|
| `POST /energy/accept` | `{revision, kcal}`: of the profile, and of the proposal | as `GET /profile`; `409` when the proposal is another one meanwhile |
| `POST /energy/refuse` | `{}` | `204`, quiet for 21 days |

Accepting changes `adjustment_kcal`, or `manual.kcal` when the energy is manual.
