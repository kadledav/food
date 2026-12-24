-- Version 8: oil, butter or a dressing that the user adds to a meal.

-- Is it that fat? At most one item of an entry is.
ALTER TABLE item ADD COLUMN added INTEGER NOT NULL DEFAULT 0 CHECK (added IN (0, 1));
-- JSON: what the user said, for one whole portion; NULL without such an item.
ALTER TABLE entry ADD COLUMN added_fat TEXT;
