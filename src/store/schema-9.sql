-- Version 9: the waist, and keeping the weight once it is reached.

-- Until versions 7 (a key for Shortcuts) and 8 (fat used to prepare a meal)
-- are among the steps, this one follows version 6 directly and its database
-- says 7. It needs nothing of them. No release may have it so.

-- One a day at most, like a weight.
CREATE TABLE waist (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    date TEXT NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    cm REAL NOT NULL,
    PRIMARY KEY (user_id, date)
) STRICT, WITHOUT ROWID;

CREATE TABLE keeping (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- The target weight at which keeping it was offered and refused.
    refused_kg REAL,
    -- The weight that is kept and since when; NULL with another goal.
    kg REAL,
    since TEXT,
    -- The weighing at which the user was told that the weight went away.
    told TEXT,
    CHECK ((kg IS NULL) = (since IS NULL) AND (kg IS NOT NULL OR told IS NULL))
) STRICT;
