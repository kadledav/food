# API

JSON over HTTP, same origin only. Every path starts with `/api`. Texts for the
user (messages, reasons) are Czech, everything else is English.

- **Login** is an `HttpOnly` cookie, nothing to handle in scripts. `401` means
  logged out: go to the login page.
- **Errors** have a status and `{ "message": "Czech sentence" }` to show as it is:
  `401` logged out, `403` administrators only, `404` not there (also for things of
  others), `409` the page is stale or the thing exists (reload, show the message),
  `422` refused input, `429` too many attempts, `500` failure. Addresses that do
  not parse (`/entries/x`, a wrong date) give `400` with plain text.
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
call), `bad_key`, `busy`, `unavailable`, `timeout`, `bad_request`, `refused`,
`too_long`, `unusable`, `no_food`. Nothing is ever sent again on its own.

`photo` is `null` without one. Pictures: `GET /photos/{id}/small/{version}` and
`/large/`. When `large` is `false`, the photo was deleted after 30 days, only the
thumbnail is left and the analysis cannot be repeated.

`question: {text, options: [2 to 3 texts]}` may come with a `done` entry (never
with a query). It is optional: the entry is valid without an answer.

`POST /entries/{id}/analyse` and `POST /queries/{id}/analyse` with
`{revision, precise?, answer?}` run it again, always as one more analysis of the
daily limit: another try after a failure, `precise: true` for the stronger model,
`answer` (at most 100 characters) to the question. `409` when it already runs.

## Entries

```json
{ "id": 12, "revision": 2, "date": "2026-03-01", "time": "12:10", "meal": "lunch",
  "title": "Kuře s rýží",
  "items": [{ "name": "rýže", "grams": 180, "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1 }],
  "totals": { "kcal": 235, "protein": 5, "carbs": 50, "fat": 1, "fat_high": 2, "fiber": 1 },
  "flags": ["fried"], "confidence": "medium", "label": null,
  "verdict": { "level": "careful", "reason": "Smažené." },
  "analysis": null }
```

- `meal`: `breakfast`, `morning_snack`, `lunch`, `afternoon_snack`, `dinner`, `late_snack`.
- `flags`: `fried`, `fatty_meat`, `cream`, `alcohol`, `spicy`, `bloating`.
- `fat_high` is the upper estimate of fat; limits and verdicts count with it.
- `confidence`: `low`, `medium`, `high`, or `null` for an entry by hand.
- `verdict` only with the diet on and with items: `ok`, `careful`, `avoid`.
- `analysis` is `null` for an entry by hand or a copy.
- `label: {name, per_100: Values}`: a product read from its package, waits for a decision.

| Request | Body | Answer |
|---|---|---|
| `POST /entries` | `{key, date?, time?, meal?, title?, flags?, items}` | `Entry` |
| `GET /entries/{id}` | | `Entry` |
| `PUT /entries/{id}` | `{revision, date, time, meal, title, flags, items}` | `Entry` |
| `DELETE /entries/{id}` | | `204`, with its photo |
| `POST /entries/{id}/copy` | `{key, date?, time?, meal?}` | the new `Entry` |
| `POST /entries/{id}/skip-question` | `{revision}` | `Entry` |
| `POST /entries/{id}/label` | `{revision, save}` | `{food: Food or null, entry}`; saving replaces a food of the same name |

`items` (1 to 30) are either whole, `{name, grams, kcal, protein, carbs, fat,
fat_high?, fiber?}`, or a portion of an own food, `{food_id, grams}`. Without a
`title` the entry is called after its first item.

`PUT` replaces everything. Changing the title, flags or items while the analysis
is `pending` or `running` cancels it: what the user wrote wins. Changing only the
date, time or meal does not (send the content as it was, also empty).

## Queries

"May I eat this?" Never counted in days, statistics or the export. A query with
its photo is deleted after 30 days.

```json
{ "id": 3, "revision": 2, "created": 1772360000,
  "diet": { "limits": { "meal": 15, "day": 50 }, "eaten": 31.5, "left": 18.5 },
  "dishes": [{ "position": 1, "title": "Kuře s rýží", "items": [], "totals": {}, "flags": [],
               "tip": "Bez omáčky.", "typical": true, "verdict": { "level": "ok", "reason": "Nejvýš 8 g tuku." },
               "entry_id": null }],
  "analysis": {} }
```

- 1 to 20 `dishes`, with the diet on from the most suitable one, else in the order
  of the menu. `position` (from 0) names a dish, it is not its place in the list.
- Verdicts are made at every reading, from the limits and what was eaten today.
  Without the diet `verdict` and `diet` are `null`.
- `typical`: the values are only usual for a dish of that name; say so.
- `tip` may be `null`. `entry_id` is set when the dish was eaten.

| Request | Body | Answer |
|---|---|---|
| `GET /queries?before=ID` | | `[Query]`, the latest 20 older than `before` |
| `GET /queries/{id}` | | `Query` |
| `DELETE /queries/{id}` | | `204`; entries made from it stay |
| `POST /queries/{id}/dishes/{position}/eat` | `{revision, date?, time?, meal?}` | the `Entry`; tapped twice, the same one |

## Days and statistics

| Request | Answer |
|---|---|
| `GET /days/{date}` | `{date, target, totals, diet, entries}`, entries in the order of time |
| `GET /statistics?from=&to=` | `{days: [{date, kcal, …}], average, target, fat_limit}`, at most 366 days |
| `GET /recent` | `{items: [Item], meals: [{entry_id, date, title, kcal}]}`, 30 latest of each |
| `GET /export/csv?from=&to=`, `GET /export/json?from=&to=` | a file to download, use a plain link |

`target` = `{kcal, protein, carbs, fat, fiber}` or `null` when the profile is not
filled in. `diet` is as in a query. `days` has only days with something eaten and
`average` (`null` without any) is over those days.

## Profile, weights, own foods

```json
{ "revision": 1, "weight_kg": 65, "target": {},
  "profile": { "height_cm": 170, "birth_year": 1990, "sex": "female", "activity": "light", "goal": "keep",
               "manual": { "kcal": null, "protein": null, "carbs": null, "fat": null, "fiber": null },
               "hand_cm": null, "diet": { "enabled": false, "limits": { "meal": 15, "day": 50 } } } }
```

- `sex`: `female`, `male`. `activity`: `sedentary`, `light`, `moderate`, `high`,
  `very_high`. `goal`: `lose`, `keep`, `gain`. These and the numbers may be `null`.
- The target needs all of them and a weight; each value of `manual` replaces the
  computed one. `weight_kg` is the last weight, saved through `/weights`.
- `hand_cm`: from the wrist to the tip of the middle finger, 10 to 30.

| Request | Body | Answer |
|---|---|---|
| `GET /profile` | | as above, `revision` 0 when nothing was saved |
| `PUT /profile` | `{revision, profile}`, the whole profile | as above |
| `GET /weights?from=&to=` | | `[{date, kg}]` |
| `PUT /weights/{date}` | `{kg}`, one a day, the last one stays | `204` |
| `DELETE /weights/{date}` | | `204` |
| `GET /foods` | | `[Food]` by name |
| `POST /foods` | `{name, per_100: Values}` | `Food`; `409` when the name exists |
| `PUT /foods/{id}` | `{revision, name, per_100}` | `Food`; entries keep their values |
| `DELETE /foods/{id}` | | `204` |

`Food` = `{id, revision, name, per_100: {kcal, protein, carbs, fat, fat_high, fiber}}`.
