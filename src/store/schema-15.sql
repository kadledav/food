-- Version 15: keys with which a program of a person reads their diary. A table
-- of its own, so that no key is ever good for what the other kind is for.

-- In both kinds, so that one code looks after them. A key of a shortcut never
-- ends by itself: NULL.
ALTER TABLE shortcut_key ADD COLUMN ends INTEGER;

CREATE TABLE reading_key (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- Of the key only this is stored.
    digest TEXT NOT NULL UNIQUE,
    -- All in seconds since 1970; `used` is NULL before the first request.
    created INTEGER NOT NULL,
    used INTEGER,
    -- From then on it opens nothing. There is none without an end.
    ends INTEGER NOT NULL
) STRICT;
CREATE INDEX reading_key_user ON reading_key (user_id);
