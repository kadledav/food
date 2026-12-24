-- AUTOINCREMENT: an id of something deleted is never used again, so neither a
-- late answer of the model nor a remembered address can meet another row.

CREATE TABLE user (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    revision INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL,
    -- The name in lower case.
    name_key TEXT NOT NULL UNIQUE,
    password TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('admin', 'user')),
    blocked INTEGER NOT NULL DEFAULT 0 CHECK (blocked IN (0, 1)),
    created INTEGER NOT NULL
) STRICT;

-- Of tokens only digests are stored.
CREATE TABLE session (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX session_user ON session (user_id);

-- Devices that logged in to the account before.
CREATE TABLE device (
    digest TEXT PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    expires INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX device_user ON device (user_id);

CREATE TABLE profile (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL,
    data TEXT NOT NULL
) STRICT;

CREATE TABLE weight (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    kg REAL NOT NULL,
    PRIMARY KEY (user_id, date)
) STRICT, WITHOUT ROWID;

-- Own foods, values in 100 g.
CREATE TABLE food (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    name TEXT NOT NULL,
    name_key TEXT NOT NULL,
    kcal REAL NOT NULL,
    protein REAL NOT NULL,
    carbs REAL NOT NULL,
    fat REAL NOT NULL,
    fat_high REAL NOT NULL,
    fiber REAL NOT NULL,
    -- JSON: list of flags for the diet, null when nobody knows.
    flags TEXT NOT NULL,
    UNIQUE (user_id, name_key)
) STRICT;

-- Something the model was asked to look at, for a diary entry or a query.
CREATE TABLE analysis (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    task TEXT NOT NULL CHECK (task IN ('meal', 'dishes')),
    state TEXT NOT NULL CHECK (state IN ('pending', 'running', 'done', 'failed')),
    -- Grows whenever an answer on its way stops being wanted.
    attempt INTEGER NOT NULL DEFAULT 1,
    precise INTEGER NOT NULL DEFAULT 0 CHECK (precise IN (0, 1)),
    note TEXT NOT NULL,
    failure TEXT,
    -- JSON: what the model wants to know.
    question TEXT,
    -- The last question the user answered, and the answer.
    asked TEXT,
    answer TEXT,
    queued INTEGER NOT NULL
) STRICT;
CREATE INDEX analysis_user ON analysis (user_id);
CREATE INDEX analysis_pending ON analysis (queued, id) WHERE state = 'pending';

CREATE TABLE photo (
    analysis_id INTEGER PRIMARY KEY REFERENCES analysis (id) ON DELETE CASCADE,
    version TEXT NOT NULL,
    created INTEGER NOT NULL,
    small BLOB NOT NULL,
    -- NULL when it was too old to keep.
    large BLOB
) STRICT;
CREATE INDEX photo_large ON photo (created) WHERE large IS NOT NULL;

CREATE TABLE entry (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    date TEXT NOT NULL,
    time TEXT NOT NULL,
    meal TEXT NOT NULL,
    title TEXT NOT NULL,
    -- How many times the first estimate the items stand for.
    portion REAL NOT NULL DEFAULT 1,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    confidence TEXT,
    -- JSON: a product read from its package, until it is saved or refused.
    label TEXT,
    analysis_id INTEGER UNIQUE REFERENCES analysis (id)
) STRICT;
CREATE INDEX entry_day ON entry (user_id, date, time, id);

CREATE TABLE item (
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    name TEXT NOT NULL,
    grams REAL NOT NULL,
    kcal REAL NOT NULL,
    protein REAL NOT NULL,
    carbs REAL NOT NULL,
    fat REAL NOT NULL,
    fat_high REAL NOT NULL,
    fiber REAL NOT NULL,
    PRIMARY KEY (entry_id, position)
) STRICT, WITHOUT ROWID;

-- "May I eat this?": never a part of the diary.
CREATE TABLE query (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    created INTEGER NOT NULL,
    analysis_id INTEGER NOT NULL UNIQUE REFERENCES analysis (id)
) STRICT;
CREATE INDEX query_user ON query (user_id, id);
CREATE INDEX query_created ON query (created);

CREATE TABLE dish (
    query_id INTEGER NOT NULL REFERENCES query (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    title TEXT NOT NULL,
    -- JSON: list of items.
    items TEXT NOT NULL,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    tip TEXT,
    typical INTEGER NOT NULL CHECK (typical IN (0, 1)),
    -- The entry it was eaten as.
    entry_id INTEGER REFERENCES entry (id) ON DELETE SET NULL,
    PRIMARY KEY (query_id, position)
) STRICT, WITHOUT ROWID;
CREATE INDEX dish_entry ON dish (entry_id) WHERE entry_id IS NOT NULL;

-- Keys that clients gave to their requests, so that a repeated request finds
-- what the first one made, or that it was deleted since.
CREATE TABLE request_key (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    created INTEGER NOT NULL,
    entry_id INTEGER REFERENCES entry (id) ON DELETE SET NULL,
    query_id INTEGER REFERENCES query (id) ON DELETE SET NULL,
    PRIMARY KEY (user_id, key)
) STRICT, WITHOUT ROWID;
CREATE INDEX request_key_created ON request_key (created);
CREATE INDEX request_key_entry ON request_key (entry_id) WHERE entry_id IS NOT NULL;
CREATE INDEX request_key_query ON request_key (query_id) WHERE query_id IS NOT NULL;

-- Started estimates, for the daily limit.
CREATE TABLE usage (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    count INTEGER NOT NULL,
    PRIMARY KEY (user_id, day)
) STRICT, WITHOUT ROWID;
