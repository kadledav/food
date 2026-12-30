-- Version 15: keys with which a program of a person reads their diary, and what
-- the model said before anybody changed it. The keys have a table
-- of their own, so that none is ever good for what the other kind is for.

-- In both kinds, so that one code looks after them. A key of a shortcut never
-- ends by itself: NULL.
ALTER TABLE shortcut_key ADD COLUMN ends INTEGER;
-- A random text of the page that asked for the key: by it the page finds what
-- its own request has made when the answer got lost. NULL is unknown.
ALTER TABLE shortcut_key ADD COLUMN attempt TEXT;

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
    ends INTEGER NOT NULL,
    attempt TEXT
) STRICT;
CREATE INDEX reading_key_user ON reading_key (user_id);

-- What a model said about an entry, as it was before anybody changed it: its
-- first answer and, when there were more, its last one. Apart from the entry,
-- so that nothing that shows a day reads it.
CREATE TABLE model_answer (
    analysis_id INTEGER NOT NULL REFERENCES analysis (id) ON DELETE CASCADE,
    -- Of the analysis: they are in the order in which they were asked for,
    -- whichever came sooner.
    attempt INTEGER NOT NULL,
    -- NULL when it did not say which one it was.
    model TEXT,
    -- Was it asked to change the entry by a sentence, not to estimate a meal?
    correction INTEGER NOT NULL CHECK (correction IN (0, 1)),
    title TEXT NOT NULL,
    confidence TEXT NOT NULL,
    -- JSON: a list of them.
    items TEXT NOT NULL,
    PRIMARY KEY (analysis_id, attempt)
) STRICT, WITHOUT ROWID;
-- Was every answer kept since the first one? Not of what was answered before
-- this version: an answer to it now is the last one, and the first is unknown.
ALTER TABLE analysis ADD COLUMN answers_kept INTEGER NOT NULL DEFAULT 0
    CHECK (answers_kept IN (0, 1));
UPDATE analysis SET answers_kept = 1 WHERE attempt = 1 AND state <> 'done';
