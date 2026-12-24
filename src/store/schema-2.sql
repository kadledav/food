-- Version 2: own meals, and copies to several days made by one request.

CREATE TABLE meal (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    title TEXT NOT NULL,
    title_key TEXT NOT NULL,
    -- JSON: like those of a food.
    flags TEXT NOT NULL,
    -- JSON: list of items.
    items TEXT NOT NULL,
    UNIQUE (user_id, title_key)
) STRICT;

ALTER TABLE request_key ADD COLUMN meal_id INTEGER REFERENCES meal (id) ON DELETE SET NULL;
CREATE INDEX request_key_meal ON request_key (meal_id) WHERE meal_id IS NOT NULL;

-- 1 for a request that was taken back before it came.
ALTER TABLE request_key ADD COLUMN reserved INTEGER NOT NULL DEFAULT 0;
CREATE INDEX request_key_reserved ON request_key (user_id) WHERE reserved;

-- Entries of a request that made several; its other columns are empty.
CREATE TABLE request_copy (
    user_id INTEGER NOT NULL,
    key TEXT NOT NULL,
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, key, entry_id),
    FOREIGN KEY (user_id, key) REFERENCES request_key (user_id, key) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;
CREATE INDEX request_copy_entry ON request_copy (entry_id);
