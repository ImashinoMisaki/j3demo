ALTER TABLE java_artifacts
ADD COLUMN artifact_kind TEXT NOT NULL DEFAULT 'java-archive';
