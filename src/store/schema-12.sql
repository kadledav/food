-- Version 12: more photos of one meal. The first one stays where it is, in
-- `photo`: nothing is moved, so the update needs neither time nor a place on
-- the disk, whatever the diary holds.

CREATE TABLE further_photo (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    analysis_id INTEGER NOT NULL REFERENCES analysis (id) ON DELETE CASCADE,
    -- In the order the user gave them; the one in `photo` is the first.
    position INTEGER NOT NULL CHECK (position >= 2),
    -- The rest is as in `photo`.
    version TEXT NOT NULL,
    created INTEGER NOT NULL,
    small BLOB NOT NULL,
    large BLOB,
    UNIQUE (analysis_id, position),
    -- It is found by this.
    UNIQUE (analysis_id, version)
) STRICT;
CREATE INDEX further_photo_large ON further_photo (created) WHERE large IS NOT NULL;
