-- Version 8: fat used to prepare a meal, apart from the food.

-- Until version 7, a key for Shortcuts, is among the steps, this one follows
-- version 6 directly and its database says 7. No release may have it so.

-- Is it that fat? At most one item of an entry is.
ALTER TABLE item ADD COLUMN added INTEGER NOT NULL DEFAULT 0 CHECK (added IN (0, 1));
-- JSON: its estimate and what the user said, for one whole portion; NULL
-- without such an item.
ALTER TABLE entry ADD COLUMN added_fat TEXT;
