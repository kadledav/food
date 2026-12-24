-- Version 7: personal keys for shortcuts of a phone. It needs nothing from the
-- versions before but the table of users.

CREATE TABLE shortcut_key (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    -- Of the key only this is stored.
    digest TEXT NOT NULL UNIQUE,
    -- Both in seconds since 1970; NULL before the first request.
    created INTEGER NOT NULL,
    used INTEGER
) STRICT;
CREATE INDEX shortcut_key_user ON shortcut_key (user_id);
