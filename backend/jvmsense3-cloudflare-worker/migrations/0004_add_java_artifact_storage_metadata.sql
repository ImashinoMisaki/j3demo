ALTER TABLE java_artifacts
ADD COLUMN storage_encoding TEXT NOT NULL DEFAULT 'identity';

ALTER TABLE java_artifacts
ADD COLUMN stored_size_bytes INTEGER NOT NULL DEFAULT 0;

UPDATE java_artifacts
SET stored_size_bytes = size_bytes
WHERE stored_size_bytes = 0;
