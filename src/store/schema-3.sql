-- Version 3: troubles after a meal, remembered values, corrections of an
-- estimate by a sentence, proposals of energy.

CREATE TABLE trouble (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    -- The meal that caused it, as the user says. Without one it has a time.
    entry_id INTEGER UNIQUE REFERENCES entry (id) ON DELETE CASCADE,
    date TEXT,
    time TEXT,
    strength INTEGER CHECK (strength BETWEEN 1 AND 3),
    -- After the meal.
    hours REAL,
    note TEXT NOT NULL,
    CHECK ((entry_id IS NULL) = (date IS NOT NULL) AND (date IS NULL) = (time IS NULL)),
    CHECK (entry_id IS NOT NULL OR hours IS NULL)
) STRICT;
CREATE INDEX trouble_day ON trouble (user_id, date, time, id);

ALTER TABLE request_key ADD COLUMN trouble_id INTEGER REFERENCES trouble (id) ON DELETE SET NULL;
CREATE INDEX request_key_trouble ON request_key (trouble_id) WHERE trouble_id IS NOT NULL;

-- What the user made of estimated values, in 100 g.
CREATE TABLE correction (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- The name in lower case.
    name_key TEXT NOT NULL,
    -- The same for nearly the same names.
    food_key TEXT NOT NULL,
    -- JSON: values.
    per_100 TEXT NOT NULL,
    UNIQUE (user_id, name_key)
) STRICT;
CREATE INDEX correction_food ON correction (user_id, food_key);

-- JSON: list of better values for the items, NULL for none.
ALTER TABLE entry ADD COLUMN proposals TEXT;
-- JSON: what the entry was before its last correction by a sentence, until
-- something else changes it.
ALTER TABLE entry ADD COLUMN before_correction TEXT;

-- One sentence about what is wrong with the entry; NULL for an estimate from
-- the photo and the note.
ALTER TABLE analysis ADD COLUMN correction TEXT;

-- What was decided about proposals of energy.
CREATE TABLE energy_choice (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- Until when no other one is made.
    quiet_until TEXT,
    -- Older days were judged already.
    counts_from TEXT
) STRICT;
