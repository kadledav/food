# API

JSON over HTTP, same origin only. Every path starts with `/api`. Texts for the
user (messages, reasons) are Czech, everything else is English.

- **Login** is an `HttpOnly` cookie, nothing to handle in scripts. `401` means
  logged out: go to the login page.
- **Errors** have a status and `{ "message": "Czech sentence" }` to show as it is:
  `401` logged out, `403` administrators only, `404` not there (also for things of
  others), `409` the page is stale or the thing exists (reload, show the message),
  `422` refused input, `429` too many attempts or uploads, `500` failure. Without this JSON
  come: `400` with plain text for addresses that do not parse (`/entries/x`, a
  wrong date), an empty `404` for a path that is no part of the API. So read the
  message only when there is one, and have a general sentence for the rest.
- **JSON bodies** need `Content-Type: application/json`, otherwise `422`.
- **`revision`** comes with everything that can be edited. Send the one the page
  showed; `409` when it changed meanwhile. The answer has the new state.
- **`key`** makes creating safe to repeat: a random UUID made once for each thing
  the user does and used again when the request is repeated. A repetition
  returns what the first request made, `409` when that was deleted since.
- Dates are `YYYY-MM-DD`, times `HH:MM` in the time zone of the server.
- `204` has no body.

## Accounts

| Request | Body | Answer |
|---|---|---|
| `GET /session` | | see below, works logged out |
| `POST /setup` | `{code, name, password}` | `204`, logged in as the first administrator; the code is in the log of the app |
| `POST /login` | `{name, password}` | `204` |
| `POST /logout` | | `204` |
| `PUT /password` | `{old, new}` | `204`, other devices are logged out |
| `GET /users` ᴬ | | `[Account]` |
| `POST /users` ᴬ | `{name, password, role}` | `Account` |
| `PUT /users/{id}` ᴬ | `{revision, role, blocked}` | `Account`; `422` for the last active administrator |
| `PUT /users/{id}/password` ᴬ | `{password}` | `204`, the account is logged out |

ᴬ administrators only. Passwords have 8 to 200 characters, names 1 to 40.
`Account` = `{id, revision, name, role: "admin" | "user", blocked}`.

`GET /session` is the first request of the page:

```json
{ "state": "setup" }
{ "state": "login" }
{ "state": "in", "user": { "id": 1, "revision": 1, "name": "eva", "role": "admin", "blocked": false },
  "today": "2026-03-01", "analyses": { "available": true, "limit": 30, "spent": 4 } }
```

`available: false`: the server has no key, hide everything that asks the model.

## Sending a photo or a note

`POST /entries/analyse?meta=M&thumb=T` (something eaten) and
`POST /queries?meta=M&thumb=T` ("Můžu tohle?"). The body is binary:

1. `M` bytes of JSON: `{key, note?, date?, time?, meal?}`, for a query `{key, note?}`,
2. `T` bytes of the thumbnail, JPEG, at most 40 kB and 480 px,
3. the photo, JPEG, at most 600 kB and 1600 px (send 1280 px).

```js
const meta = new TextEncoder().encode(JSON.stringify({ key, note }));
fetch(`/api/entries/analyse?meta=${meta.length}&thumb=${small.size}`,
      { method: "POST", body: new Blob([meta, small, large]) });
```

Without a photo send only the JSON and `thumb=0`. A note has at most 500
characters; a photo or a note is needed. What is missing of `date`, `time` and
`meal` follows from the present moment. The answer comes at once, with
`analysis.state` `pending`; ask for the entry or the query again (every 1 to 2
seconds) until it is `done` or `failed`. Over the daily limit the thing is
stored too, as `failed` with `daily_limit`.

**Slow networks.** The body may pause for 40 s and take 3 minutes. Two uploads are
received at once; while another one waits for them, they may pause for 5 s and take
30 s more. A connection that ran out of time is closed without an answer: send the
same body with the same `key` again. One user may have 3 uploads on the way (received
or waiting); the next one gets `429` with a message, so send them one after another.

**Early refusals.** A refusal may come before the whole body was read (`401`, `422`
for a body that is too large or without a key on the server, `429`), and the browser then
often reports only a network error. After such an error call `GET /session`: when
its `state` is `in` and `analyses.available` is `true`, repeat the upload, otherwise
follow the state.

### Analysis

```json
{ "state": "pending", "precise": false, "note": "dva rohlíky", "failure": null,
  "question": null, "answer": null, "photo": { "id": 7, "version": "0a1b2c3d4e5f6071", "large": true } }
```

| State | Meaning |
|---|---|
| `pending` | waits for its turn; survives a restart |
| `running` | the model works on it |
| `done` | values are filled in, or the user wrote their own |
| `failed` | `failure: {code, message}`; earlier values stay; offer another try |

Codes: `disabled`, `daily_limit`, `interrupted` (restart of the server during the
call), `bad_key` and `misconfigured` (for the administrator, another photo does not
help), `busy`, `unavailable`, `timeout`, `bad_request` (the photo was not accepted),
`refused`, `too_long`, `unusable`, `no_food`. Nothing is ever sent again on its own.

`photo` is `null` without one. Pictures: `GET /photos/{id}/small/{version}` and
`/large/`. When `large` is `false`, the photo was deleted after 30 days, only the
thumbnail is left and the analysis cannot be repeated.

`question: {text, options: [2 to 3 texts]}` may come with a `done` entry (never
with a query). It is optional: the entry is valid without an answer.

`POST /entries/{id}/analyse` and `POST /queries/{id}/analyse` with
`{revision, precise?, answer?, note?}` run it again, always as one more analysis of
the daily limit:

- `precise: true` uses the stronger model. Without `precise` it is the usual one, but
  an `answer` goes to the model that asked.
- `answer` (at most 100 characters) to the question.
- `note` replaces the old one, an empty one deletes it. Without it the old one stays.

`409` when it already runs. `422` with a message, and nothing changes, over the daily
limit, when the large photo is gone, and for a query with a dish that is already in
the diary (some `entry_id` is set): do not offer it then.

## Entries

```json
{ "id": 12, "revision": 2, "date": "2026-03-01", "time": "12:10", "meal": "lunch",
  "title": "Kuře s rýží",
  "items": [{ "name": "rýže", "grams": 180, "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1 }],
  "totals": { "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1 },
  "portion": 1, "flags": ["fried"], "confidence": "medium", "label": null,
  "verdict": { "level": "careful", "reason": "Smažené.", "causes": ["flags"], "portion": null },
  "after": { "fat": 18.5, "kcal": 620 }, "analysis": null }
```

- `meal`: `breakfast`, `morning_snack`, `lunch`, `afternoon_snack`, `dinner`, `late_snack`.
- `portion`: how many times the meal that was estimated or written at first the `items`
  stand for, `1` at first. Only a note for the page: `items` and `totals` are already
  multiplied. To change it from 1 to 1.5, send the items times 1.5 and `portion: 1.5`.
  A copy keeps it, a new estimate sets it back to 1. More than 0, at most 20, rounded to
  hundredths.
- `flags`: a list of `fried`, `fatty_meat`, `cream`, `alcohol`, `spicy`, `bloating`;
  `[]` when none applies, `null` when nobody knows (by hand without an answer, or
  analysed with the diet off).
- `fat_high` is the upper estimate of fat; limits and verdicts count with it.
- `confidence`: `low`, `medium`, `high`, or `null` for an entry by hand.
- `verdict` only with the diet on and with items. `level`: `avoid` when the likely fat
  is over the limit of a meal; `careful` when the upper estimate is over two thirds of
  it or over what is left of the day, with any flag, and with unknown flags; else `ok`.
- `verdict.causes`: why, in the order of the sentence in `reason`, empty for `ok`:
  `meal` (the limit of a meal, or two thirds of it), `flags`, `unknown_flags`, `day`
  (over what was left of the day).
- `verdict.portion`: how much of it fits by the upper estimate both the limit of a meal
  and what was left of the day. `null`: all of it. Else one of the numbers `0.75`,
  `0.67`, `0.5`, `0.33`, `0.25`, or `0` when not even a quarter fits. The server counts
  with exact thirds.
- `after`: what is left of the day with this counted together with everything else eaten
  that day, never below zero. `fat` is `null` with the diet off, `kcal` without a target,
  all of `after` without items. Energy never changes a verdict.
- `analysis` is `null` for an entry by hand or a copy.
- `label: {name, per_100: Values}`: a product read from its package, waits for a decision.

| Request | Body | Answer |
|---|---|---|
| `POST /entries` | `{key, date?, time?, meal?, title?, portion?, flags?, items}` | `Entry` |
| `GET /entries/{id}` | | `Entry` |
| `PUT /entries/{id}` | `{revision, date, time, meal, title, portion?, flags, items}` | `Entry` |
| `DELETE /entries/{id}` | | `204`, with its photo |
| `POST /entries/{id}/copy` | `{key, date?, time?, meal?}` | the new `Entry` |
| `POST /entries/{id}/copies` | `{key, dates, time?, meal?}` | the new `[Entry]` in the order of dates |
| `POST /entries/{id}/skip-question` | `{revision}` | `Entry` |
| `POST /entries/{id}/label` | `{revision, save}` | `{food: Food or null, entry}`; saving replaces a food of the same name |

`date` may be at the latest tomorrow of the server's day (the phone's time zone may be
ahead) and not before the year 2000, else `422`. This holds wherever an entry gets its
date: here, in `/entries/analyse`, and when a dish of a query or an own meal is eaten.

`copies` writes the entry to 1 to 14 days, once to each (a repeated date counts once). It
writes either all or none. Without `time` and `meal` they are those of the copied entry, not
of the present. One `key` stands for all copies: repeated, it returns those that were not
deleted since, `409` when all were.

`items` (1 to 30) are either whole, `{name, grams, kcal, protein, carbs, fat,
fat_high?, fiber?, flags?}`, or a portion of an own food, `{food_id, grams}`. Without
a `title` the entry is called after its first item.

`flags` of the entry are what the user says about all of it. When they are `null` or
missing, they follow from the items: from own foods and from `flags` of whole items,
as `/recent` gives them. If any of those is unknown and the others have none, they are
unknown. So ask "nothing of this applies?" only when `flags` is `null`.

`PUT` replaces everything, only a missing `portion` stays as it was. Changing the
title, portion, flags or items while the analysis
is `pending` or `running` cancels it: what the user wrote wins. Changing only the
date, time or meal does not (send the content as it was, also empty).

## Queries

"May I eat this?" Never counted in days, statistics or the export. A query with
its photo is deleted after 30 days.

```json
{ "id": 3, "revision": 2, "created": 1772360000,
  "diet": { "limits": { "meal": 15, "day": 50 }, "eaten": 31.5, "left": 18.5, "missing": 0 },
  "dishes": [{ "position": 1, "title": "Kuře s rýží", "items": [], "totals": {}, "flags": [],
               "tip": "Bez omáčky.", "typical": true, "verdict": { "level": "ok", "reason": "Nejvýš 8 g tuku.", "causes": [], "portion": null },
               "after": { "fat": 10.5, "kcal": 480 }, "entry_id": null, "written": null }],
  "energy": { "target": 1800, "eaten": 885, "left": 915, "missing": 0 },
  "analysis": {} }
```

- 1 to 20 `dishes`, with the diet on from the most suitable one, else in the order
  of the menu. `position` (from 0) names a dish, it is not its place in the list.
- Verdicts are made at every reading, from the limits and what was eaten today.
  Without the diet `verdict` and `diet` are `null`.
- `typical`: the values are only usual for a dish of that name; say so.
- `tip` may be `null`. `entry_id` is set when the dish was eaten.
- `written` = `{portion, totals}` of that entry as it is in the diary now, `null` while
  there is none. `items`, `totals` and `flags` stay those of the whole dish, but `verdict`
  and `after` of an eaten dish are about what was written: half of it, or whatever the
  user made of the entry. The order of the dishes does not change by eating.
- `energy` and `after` are as in a day and an entry, for today: "tímhle 435 kcal, pak dnes
  zbývá 480".

| Request | Body | Answer |
|---|---|---|
| `GET /queries?before=ID` | | `[Query]`, the latest 20 older than `before` |
| `GET /queries/{id}` | | `Query` |
| `DELETE /queries/{id}` | | `204`; entries made from it stay |
| `POST /queries/{id}/dishes/{position}/eat` | `{revision, date?, time?, meal?, portion?}` | the `Entry`; tapped twice, the same one; `409` while the analysis runs again |

`portion` (as in an entry, 1 when missing) multiplies the items, so "half of it" needs no
second request.

## Own meals

A meal kept under a name, to be written again with one tap. It has its own copy of the
values: neither side changes the other later.

```json
{ "id": 5, "revision": 1, "title": "Ovesná kaše", "flags": [],
  "items": [{ "name": "vločky", "grams": 60, "kcal": 220, "protein": 8, "carbs": 36, "fat": 4, "fat_high": 5, "fiber": 6 }],
  "totals": { "kcal": 220, "protein": 8, "carbs": 36, "fat": 4, "fat_high": 5, "fiber": 6 } }
```

| Request | Body | Answer |
|---|---|---|
| `GET /meals` | | `[Meal]` by title, at most 200 |
| `POST /meals` | `{entry_id, title?}` | `Meal` with the items and flags the entry has now; `409` when the title exists |
| `PUT /meals/{id}` | `{revision, title, flags, items}`, items as in an entry | `Meal`; to rename it send the rest as it was |
| `DELETE /meals/{id}` | | `204`; entries made from it stay |
| `POST /meals/{id}/eat` | `{key, date?, time?, meal?, portion?}` | the new `Entry` with the items times `portion` |

Portion 1 is the meal as it was saved. An entry without values cannot be saved (`422`).

## Days and statistics

| Request | Answer |
|---|---|
| `GET /days/{date}` | `{date, target, totals, missing, diet, energy, meals, entries}`, entries in the order of time |
| `GET /weeks/{date}` | the balance of the last 7 days, see below |
| `GET /statistics?from=&to=` | see below, at most 366 days |
| `GET /recent` | `{items, meals}`, see below |
| `GET /export/csv?from=&to=`, `GET /export/json?from=&to=` | a file to download, use a plain link |

`target` = `{kcal, protein, carbs, fat, fiber, bounds}` or `null` when the profile is not
filled in, see the profile. `diet` is as in a query, `null` with the diet off. `energy` is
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
values.

**`missing`** is the number of entries without values (analysis waiting or failed).
Their fat is not zero but unknown: with `missing` above 0 show the totals, `left` and
averages as incomplete.

```json
{ "days": [{ "date": "2026-03-01", "kcal": 1800, "protein": 80, "carbs": 220, "fat": 41, "fat_high": 52, "fiber": 20, "missing": 1 }],
  "average": { "kcal": 1800, "protein": 80, "carbs": 220, "fat": 41, "fat_high": 52, "fiber": 20 },
  "missing": 1, "target": null, "fat_limit": 50,
  "fat_sources": [{ "title": "Smažený sýr", "fat": 62, "fat_high": 75, "count": 2 }] }
```

- `days` has only days with an entry. A day whose entries are all without values has
  zeros and is not counted in `average` (`null` when no day has values).
- `fat_sources`: up to five titles that brought the most fat (`fat`) in the period,
  `count` is how many times. Empty when nothing had any fat.

### The last 7 days

```json
{ "from": "2026-02-22", "to": "2026-02-28", "days": 5,
  "energy": { "eaten": 9100, "target": 9000, "difference": 100 },
  "fat": { "eaten": 210, "target": 250, "difference": -40 },
  "low_days": 0 }
```

- `to` is the asked day, at the latest yesterday: today is not over, so it would look like
  too little.
- Only complete days count, `days` says how many: all their entries have values and they
  are of at least two kinds of meal. `target` is that of a day times `days`, so all 7 days
  give 7 times the target. Say "za 5 zapsaných dní".
- `fat` with the diet on is the upper estimate against the limit of a day, without it the
  likely fat against the target.
- `energy` and `fat` are `null` when no day counts or there is nothing to compare with.
- `low_days`: how many complete days in a row up to `to` had far too little energy, `0` when
  fewer than 3. Far too little is under two thirds of the target, or under 800 kcal whatever
  the target is. Either something was not written or the user eats too little: ask kindly,
  never praise it.

`/recent` has 30 different items and meals: those eaten most often in the last 60 days
first, and when there are fewer of them, older ones from the latest:

```json
{ "items": [{ "name": "rýže", "grams": 180, "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1,
              "flags": [], "count": 4 }],
  "meals": [{ "entry_id": 12, "date": "2026-03-01", "title": "Kuře s rýží", "kcal": 435, "count": 3 }] }
```

An item can be put into `items` of a new entry as it is, with its `flags`. A meal is
written again with `POST /entries/{entry_id}/copy`, which keeps its flags.

## Profile, weights, own foods

```json
{ "revision": 1, "weight_kg": 65,
  "target": { "kcal": 1610, "protein": 91, "carbs": 190, "fat": 54, "fiber": 25,
              "bounds": { "kcal": null, "protein": null, "fat": null } },
  "profile": { "height_cm": 170, "birth_year": 1990, "sex": "female", "activity": "light", "goal": "lose",
               "pace": 0.25, "target_weight_kg": 60,
               "manual": { "kcal": null, "protein": null, "carbs": null, "fat": null, "fiber": null },
               "hand_cm": null, "diet": { "enabled": false, "limits": { "meal": 15, "day": 50 } } } }
```

- `sex`: `female`, `male`. `activity`: `sedentary`, `light`, `moderate`, `high`,
  `very_high`. `goal`: `lose`, `keep`, `gain`. These and the numbers may be `null`.
- `pace`: kg a week for the goal `lose`, `0.25` (also when missing) or `0.5`, nothing else.
  A kilogram stands for 7700 kcal, so these are 275 and 550 kcal a day less.
- `target_weight_kg` may be `null`. It needs a height and a BMI of at least 18.5, else `422`
  with a kind message that says the lowest weight.
- The target needs sex, height, birth year, activity, goal and a weight; each value of
  `manual` replaces the computed one. `weight_kg` is the last weight, saved through
  `/weights`.
- `target.bounds`: what kept a computed value from being what the goal alone would give, so
  that the page can explain it; `null` when nothing did or the value is manual.
  - `kcal`: `floor` (never under 1200 kcal for women, 1500 for men), `resting` (never under
    what the body needs at rest), `underweight` (BMI under 18.5: losing takes nothing off).
    Losing is then slower than the pace.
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
| `PUT /weights/{date}` | `{kg}`, one a day, the last one stays | `204` |
| `DELETE /weights/{date}` | | `204` |
| `GET /foods` | | `[Food]` by name |
| `POST /foods` | `{name, per_100: Values, flags?}` | `Food`; `409` when the name exists |
| `PUT /foods/{id}` | `{revision, name, per_100, flags?}` | `Food`; entries keep their values |
| `DELETE /foods/{id}` | | `204` |

`Food` = `{id, revision, name, per_100: {kcal, protein, carbs, fat, fat_high, fiber},
flags}`. `flags` is `null` until the user says which apply (`[]`: none); a food saved
from its package starts with `null`.

### Trend of the weight

```json
{ "points": [{ "date": "2026-03-01", "kg": 65.4, "trend": 64.91 }],
  "now": { "trend": 64.91, "per_week": -0.31 },
  "goal": { "kg": 60, "estimate": { "from": "2026-05-24", "to": "2026-08-10" }, "reason": null } }
```

- `points`: the days of the period with a weight. `trend` is the smoothed weight: a line
  through the weights of the 28 days up to that day, taken at that day. Missing days do not
  matter, draw it as a line between the points.
- `now` is the trend at the last weight up to today, whatever the period is, `null` without
  one in the last 28 days. `per_week` is the change in kg, `null` with too few weights.
- `goal`: `null` without a target weight. `estimate` is the range of days when the trend
  reaches it if it goes on like this; it holds in about two cases of three, so say "asi".
  Else it is `null` and `reason` = `{code, message}` says
  why, the message is Czech:

| Code | Meaning |
|---|---|
| `reached` | the trend is there already |
| `few_data` | at least 4 weights are needed in the last 28 days, the first and the last at least 14 days apart |
| `other_way` | the trend goes away from it or stands still |
| `unclear` | it goes there, but so unevenly that it may as well stand still |
| `too_far` | later than in two years |
