-- 017_grade_sync.sql - Grade Export and Synchronization History
PRAGMA foreign_keys = ON;

-- Grade sync configuration (stored per exam version or provider)
CREATE TABLE IF NOT EXISTS grade_sync_config(
  config_id TEXT PRIMARY KEY,
  exam_version_id TEXT,
  provider_id TEXT,
  sync_type TEXT NOT NULL CHECK(sync_type IN ('apogee','moodle','canvas','webhook','manual')),
  endpoint_url TEXT,
  auth_config_json TEXT,
  scale TEXT NOT NULL CHECK(scale IN ('french_20','letter','ects')) DEFAULT 'french_20',
  enabled INTEGER NOT NULL DEFAULT 1,
  created_at_ms INTEGER NOT NULL,
  created_by_user_id INTEGER NOT NULL,
  
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE CASCADE,
  FOREIGN KEY(created_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

-- Grade export history
CREATE TABLE IF NOT EXISTS grade_exports(
  export_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  config_id TEXT,
  export_format TEXT NOT NULL CHECK(export_format IN ('json','csv','xml')),
  scale TEXT NOT NULL CHECK(scale IN ('french_20','letter','ects')),
  grade_count INTEGER NOT NULL,
  exported_at_ms INTEGER NOT NULL,
  exported_by_user_id INTEGER NOT NULL,
  file_path TEXT,
  
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE RESTRICT,
  FOREIGN KEY(config_id) REFERENCES grade_sync_config(config_id) ON DELETE SET NULL,
  FOREIGN KEY(exported_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_grade_exports_exam ON grade_exports(exam_version_id, exported_at_ms);

-- Grade push history (for automatic sync to external systems)
CREATE TABLE IF NOT EXISTS grade_push_log(
  push_id TEXT PRIMARY KEY,
  export_id TEXT NOT NULL,
  config_id TEXT NOT NULL,
  ts_ms INTEGER NOT NULL,
  success INTEGER NOT NULL,
  response_json TEXT,
  error_message TEXT,
  
  FOREIGN KEY(export_id) REFERENCES grade_exports(export_id) ON DELETE CASCADE,
  FOREIGN KEY(config_id) REFERENCES grade_sync_config(config_id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_grade_push_log_ts ON grade_push_log(ts_ms);
CREATE INDEX IF NOT EXISTS idx_grade_push_log_config ON grade_push_log(config_id, ts_ms);
