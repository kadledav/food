-- Version 16: whose the values of an entry are, and the notes that came later.

-- As the model found them, corrected by it after a sentence of the user, changed
-- by hand, or changed in one of these ways. The portion and the added fat have
-- their own columns. NULL when nobody knows: nothing said it before this version.
ALTER TABLE entry ADD COLUMN whose TEXT
    CHECK (whose IN ('found', 'corrected', 'by_hand', 'changed'));
-- The note that the values of the entry were estimated from. The one in `note`
-- may be of a later analysis that has not ended, or has failed. NULL is unknown.
ALTER TABLE analysis ADD COLUMN found_by TEXT;
UPDATE analysis SET found_by = note WHERE state = 'done';

-- The text that the model was asked with: the note or, for a correction, the
-- sentence. NULL for the answers kept before this version.
ALTER TABLE model_answer ADD COLUMN note TEXT;

-- By hand is what a model has never said how sure it is of, and what was written
-- over a correction, which forgets what was there before it. Corrected or found
-- is only what nothing else has touched. Any other trace of a change says no more
-- than that there was one. One of them is a revision that is too low: an analysis
-- adds one attempt and two revisions, one that has not ended or has failed and a
-- change by hand one of each.
UPDATE entry SET whose = (
    SELECT CASE
        WHEN confidence IS NULL
            OR (correction IS NOT NULL AND state = 'done' AND before_correction IS NULL)
            THEN 'by_hand'
        WHEN correction IS NOT NULL AND state = 'done' AND attempt = 2 AND revision = 4
            THEN 'corrected'
        WHEN before_correction IS NOT NULL OR added_fat IS NOT NULL
            OR portion <> 1 OR flags_said OR unknown <> '[]'
            OR (correction IS NOT NULL AND state <> 'failed')
            OR revision + (state <> 'done') < 2 * attempt THEN 'changed'
        WHEN attempt = 1 AND revision = 2 THEN 'found'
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
