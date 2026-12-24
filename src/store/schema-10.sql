-- Version 10: the second step of logging in, codes of an authenticator app. It
-- needs nothing from the versions before but the table of users.

CREATE TABLE second_step (
    user_id INTEGER PRIMARY KEY REFERENCES user (id) ON DELETE CASCADE,
    -- As it is: a code cannot be checked with a digest of it.
    secret BLOB NOT NULL CHECK (length(secret) = 20),
    -- 0 until the first right code; then nobody logs in without one.
    active INTEGER NOT NULL DEFAULT 0 CHECK (active IN (0, 1)),
    -- When the secret was given out, in seconds: it waits only so long for that code.
    started INTEGER NOT NULL,
    -- The last step of time whose code was used. No older one is taken.
    used INTEGER NOT NULL DEFAULT 0,
    -- How many sets of recovery codes were made; only the last one holds.
    recovery_set INTEGER NOT NULL DEFAULT 0,
    -- 1 since somebody said that they have the codes of this set.
    recovery_seen INTEGER NOT NULL DEFAULT 0 CHECK (recovery_seen IN (0, 1))
) STRICT;

-- Codes for one use, for when the app with the others is lost.
CREATE TABLE recovery_code (
    user_id INTEGER NOT NULL REFERENCES second_step (user_id) ON DELETE CASCADE,
    -- Of the code only this is stored.
    digest TEXT NOT NULL,
    PRIMARY KEY (user_id, digest)
) STRICT, WITHOUT ROWID;
