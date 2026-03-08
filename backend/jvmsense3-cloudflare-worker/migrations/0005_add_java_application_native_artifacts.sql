CREATE TABLE IF NOT EXISTS java_application_native_artifacts (
  application_id INTEGER NOT NULL,
  artifact_id INTEGER NOT NULL,
  file_name TEXT NOT NULL,
  position INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (application_id, position),
  FOREIGN KEY (application_id) REFERENCES java_applications(id) ON DELETE CASCADE,
  FOREIGN KEY (artifact_id) REFERENCES java_artifacts(id) ON DELETE RESTRICT
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_java_application_native_artifacts_unique
ON java_application_native_artifacts (application_id, artifact_id);
