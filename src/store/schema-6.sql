-- Version 6: tables of values read from a photo.

-- What a request to the model is about. SQLite cannot change a CHECK, so the
-- column is made again.
ALTER TABLE analysis RENAME COLUMN task TO old_task;
ALTER TABLE analysis ADD COLUMN task TEXT NOT NULL DEFAULT 'meal'
    CHECK (task IN ('meal', 'dishes', 'recipe', 'label'));
UPDATE analysis SET task = old_task;
ALTER TABLE analysis DROP COLUMN old_task;

-- JSON: the product of a query with the task 'label', once it was read.
ALTER TABLE query ADD COLUMN label TEXT;
