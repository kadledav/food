-- Version 13: saturated fat, sugars and salt of what was eaten and of own
-- foods, in grams. NULL is unknown and never zero: so it is with everything
-- written before.

ALTER TABLE item ADD COLUMN saturated_fat REAL;
ALTER TABLE item ADD COLUMN sugars REAL;
ALTER TABLE item ADD COLUMN salt REAL;

ALTER TABLE food ADD COLUMN saturated_fat REAL;
ALTER TABLE food ADD COLUMN sugars REAL;
ALTER TABLE food ADD COLUMN salt REAL;
