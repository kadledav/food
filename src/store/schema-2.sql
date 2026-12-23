-- Flags may be unknown: JSON null. Until now an empty list meant that too.
ALTER TABLE food ADD COLUMN flags TEXT NOT NULL DEFAULT 'null';
UPDATE entry SET flags = 'null' WHERE flags = '[]';
UPDATE dish SET flags = 'null' WHERE flags = '[]';
