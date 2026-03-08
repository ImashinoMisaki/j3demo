CREATE TABLE IF NOT EXISTS java_artifacts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  sha256_hex TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  content_type TEXT NOT NULL,
  r2_key TEXT NOT NULL,
  created_by_user_id INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  FOREIGN KEY (created_by_user_id) REFERENCES users(id) ON DELETE RESTRICT
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_java_artifacts_sha256_hex_unique
ON java_artifacts (sha256_hex);

CREATE UNIQUE INDEX IF NOT EXISTS idx_java_artifacts_r2_key_unique
ON java_artifacts (r2_key);

CREATE TABLE IF NOT EXISTS java_user_artifacts (
  user_id INTEGER NOT NULL,
  artifact_id INTEGER NOT NULL,
  file_name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, artifact_id),
  FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE,
  FOREIGN KEY (artifact_id) REFERENCES java_artifacts(id) ON DELETE CASCADE
) STRICT;

CREATE INDEX IF NOT EXISTS idx_java_user_artifacts_user_updated
ON java_user_artifacts (user_id, updated_at DESC, artifact_id DESC);

CREATE TABLE IF NOT EXISTS java_applications (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  owner_user_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  main_class TEXT NOT NULL,
  entry_artifact_id INTEGER NOT NULL,
  entry_file_name TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  FOREIGN KEY (owner_user_id) REFERENCES users(id) ON DELETE CASCADE,
  FOREIGN KEY (entry_artifact_id) REFERENCES java_artifacts(id) ON DELETE RESTRICT
) STRICT;

CREATE INDEX IF NOT EXISTS idx_java_applications_owner_updated
ON java_applications (owner_user_id, updated_at DESC, id DESC);

CREATE TABLE IF NOT EXISTS java_application_classpath_artifacts (
  application_id INTEGER NOT NULL,
  artifact_id INTEGER NOT NULL,
  file_name TEXT NOT NULL,
  position INTEGER NOT NULL,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (application_id, position),
  FOREIGN KEY (application_id) REFERENCES java_applications(id) ON DELETE CASCADE,
  FOREIGN KEY (artifact_id) REFERENCES java_artifacts(id) ON DELETE RESTRICT
) STRICT;

CREATE UNIQUE INDEX IF NOT EXISTS idx_java_application_classpath_artifacts_unique
ON java_application_classpath_artifacts (application_id, artifact_id);
