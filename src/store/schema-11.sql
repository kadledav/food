-- Version 11: login by Google. It needs nothing from the versions before but
-- the tables of users and of sessions.

CREATE TABLE google (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- The Google account by which this one is opened, by its id that never
    -- changes. Null for an invitation: who comes first with the verified
    -- address below is the one.
    sub TEXT UNIQUE,
    -- In lower case. Once `sub` is known it is only a label.
    email TEXT NOT NULL UNIQUE,
    created INTEGER NOT NULL
) STRICT;

-- Those that a password has opened end when passwords are not used any more.
ALTER TABLE session ADD COLUMN by_google INTEGER NOT NULL DEFAULT 0;
