-- Version 14: what the answers of the model cost, the daily limit of single
-- accounts, and the last day when somebody used one. Of the past only what is
-- in the diary is known.

-- How many requests to the model an account may make in a day. NULL is as many
-- as the settings of the server say, 0 none at all.
ALTER TABLE user ADD COLUMN daily_analyses INTEGER CHECK (daily_analyses >= 0);
-- Which models work for it, as JSON. NULL is the default.
ALTER TABLE user ADD COLUMN models TEXT;
-- The last day when it was used; NULL is not since this version.
ALTER TABLE user ADD COLUMN used_on TEXT;

-- Every call of the model, whatever happens later with what it was about: only
-- numbers, nothing of what somebody ate or asked.
CREATE TABLE model_call (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    -- When it was over, in seconds, and the day that was then in the time zone
    -- of the app. Until then when it was sent.
    ended INTEGER NOT NULL,
    day TEXT NOT NULL,
    task TEXT NOT NULL,
    precise INTEGER NOT NULL CHECK (precise IN (0, 1)),
    -- 'sent' until it is over; 'failed' without an answer: then nobody knows of
    -- any price.
    result TEXT NOT NULL CHECK (result IN ('sent', 'used', 'unusable', 'failed')),
    -- The one that answered.
    model TEXT,
    input INTEGER NOT NULL DEFAULT 0,
    cache_written INTEGER NOT NULL DEFAULT 0,
    cache_read INTEGER NOT NULL DEFAULT 0,
    output INTEGER NOT NULL DEFAULT 0,
    -- In millionths of a dollar by the prices of that day. NULL is unknown.
    cost INTEGER,
    CHECK ((result IN ('sent', 'failed')) = (model IS NULL))
) STRICT;
-- With all that is counted, so that the sums read nothing else.
CREATE INDEX model_call_day ON model_call (user_id, day, result, cost);

-- Since when the calls and the use of accounts are written down: the day of the
-- first start of this version, in the time zone of the app.
CREATE TABLE counting (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    since TEXT NOT NULL
) STRICT;

-- The sizes of photos. Without it every photo would be touched to add them up.
CREATE INDEX photo_bytes ON photo (length(small) + coalesce(length(large), 0));
CREATE INDEX further_photo_bytes ON further_photo (length(small) + coalesce(length(large), 0));
