-- Version 5: recipes, which are own meals for more portions, and food with
-- ingredients that nobody knows the values of.

-- The items of a meal are for so many portions.
ALTER TABLE meal ADD COLUMN portions INTEGER NOT NULL DEFAULT 1 CHECK (portions >= 1);
-- What all of the finished food weighs; NULL when nobody weighed it.
ALTER TABLE meal ADD COLUMN cooked_grams REAL;
-- JSON: names of what is in it besides the items, with unknown values.
ALTER TABLE meal ADD COLUMN unknown TEXT NOT NULL DEFAULT '[]';
ALTER TABLE entry ADD COLUMN unknown TEXT NOT NULL DEFAULT '[]';

-- One more task. A new column takes the place of the old one: the table itself
-- cannot be made anew without deleting what refers to it.
ALTER TABLE analysis RENAME COLUMN task TO old_task;
ALTER TABLE analysis ADD COLUMN task TEXT NOT NULL DEFAULT 'meal'
    CHECK (task IN ('meal', 'dishes', 'recipe'));
UPDATE analysis SET task = old_task;
ALTER TABLE analysis DROP COLUMN old_task;

-- Recipes as the model read them, until the user confirms them.
CREATE TABLE draft (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    revision INTEGER NOT NULL DEFAULT 1,
    -- Seconds since 1970.
    created INTEGER NOT NULL,
    analysis_id INTEGER NOT NULL UNIQUE REFERENCES analysis (id),
    -- JSON; NULL before the first estimate.
    recipe TEXT,
    -- The own meal it was saved as.
    meal_id INTEGER REFERENCES meal (id) ON DELETE SET NULL
) STRICT;
CREATE INDEX draft_user ON draft (user_id, id);
CREATE INDEX draft_created ON draft (created);
CREATE INDEX draft_meal ON draft (meal_id) WHERE meal_id IS NOT NULL;

ALTER TABLE request_key ADD COLUMN draft_id INTEGER REFERENCES draft (id) ON DELETE SET NULL;
CREATE INDEX request_key_draft ON request_key (draft_id) WHERE draft_id IS NOT NULL;
