-- Version 4: barcodes, products of Open Food Facts, units and sources of
-- values.

-- What the values of a food are for 100 of.
ALTER TABLE food ADD COLUMN unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml'));

-- Barcodes that an own food is found by.
CREATE TABLE food_code (
    user_id INTEGER NOT NULL REFERENCES user (id) ON DELETE CASCADE,
    code TEXT NOT NULL,
    food_id INTEGER NOT NULL REFERENCES food (id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, code)
) STRICT, WITHOUT ROWID;
CREATE INDEX food_code_food ON food_code (food_id);

-- `grams` are millilitres with the unit ml.
ALTER TABLE item ADD COLUMN unit TEXT NOT NULL DEFAULT 'g' CHECK (unit IN ('g', 'ml'));
-- NULL for an estimate and for what was written by hand.
ALTER TABLE item ADD COLUMN source TEXT CHECK (source IN ('own_food', 'open_food_facts'));
-- The barcode it was written by.
ALTER TABLE item ADD COLUMN code TEXT;
CREATE INDEX item_code ON item (code) WHERE code IS NOT NULL;
-- Did the user say the flags of this very entry? They may also follow from
-- something else or be a guess of the model.
ALTER TABLE entry ADD COLUMN flags_said INTEGER NOT NULL DEFAULT 0 CHECK (flags_said IN (0, 1));

-- Products of Open Food Facts, under the Open Database License: apart from
-- everything that users wrote, and of nobody.
CREATE TABLE product (
    code TEXT PRIMARY KEY,
    -- When these values came, in seconds since 1970.
    fetched INTEGER NOT NULL,
    -- When newer ones were asked for the last time, also in vain.
    checked INTEGER NOT NULL,
    -- JSON: the product.
    data TEXT NOT NULL
) STRICT, WITHOUT ROWID;
CREATE INDEX product_fetched ON product (fetched);
