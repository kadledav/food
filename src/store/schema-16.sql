-- Version 16: whose the values of an entry are, and the notes that came later.

-- Are they still what the model found, but for the portion and the added fat,
-- which have their own columns? 0 as soon as the user or a sentence of the user
-- changed them, NULL when nobody knows: nothing said it before this version.
ALTER TABLE entry ADD COLUMN as_found INTEGER CHECK (as_found IN (0, 1));
-- The note that the values of the entry were estimated from. The one in `note`
-- may be of a later analysis that has not ended, or has failed. NULL is unknown.
ALTER TABLE analysis ADD COLUMN found_by TEXT;
UPDATE analysis SET found_by = note WHERE state = 'done';

-- 1 only for what was estimated once and never touched. 0 where there is any
-- trace of a change. One of them is a revision that is too low: an analysis adds
-- one attempt and two revisions, one that has not ended or has failed and a
-- change by hand one of each.
UPDATE entry SET as_found = (
    SELECT CASE
        WHEN confidence IS NULL OR before_correction IS NOT NULL OR added_fat IS NOT NULL
            OR portion <> 1 OR flags_said OR unknown <> '[]'
            OR (correction IS NOT NULL AND state <> 'failed')
            OR revision + (state <> 'done') < 2 * attempt THEN 0
        WHEN attempt = 1 AND revision = 2 THEN 1
    END
    FROM analysis WHERE analysis.id = analysis_id
);

-- Keys of the notes that an entry has got: a request that comes again because
-- its answer got lost is known by its key, never by its words.
CREATE TABLE note_key (
    entry_id INTEGER NOT NULL REFERENCES entry (id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    PRIMARY KEY (entry_id, key)
) STRICT, WITHOUT ROWID;
