-- 022_grade_sync_config.sql - Grade Sync Configuration

CREATE TABLE IF NOT EXISTS grade_sync_config(
  sync_config_id TEXT PRIMARY KEY,
  exam_id TEXT NOT NULL,
  provider_id TEXT,
  sync_enabled INTEGER NOT NULL DEFAULT 0,
  auto_sync INTEGER NOT NULL DEFAULT 0,
  sync_url TEXT,
  sync_format TEXT CHECK(sync_format IN ('JSON', 'CSV', 'XML')),
  sync_scale TEXT CHECK(sync_scale IN ('french_20', 'letter', 'ects', 'percentage')),
  auth_config_json TEXT,
  last_sync_ms INTEGER,
  last_sync_status TEXT,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  FOREIGN KEY(exam_id) REFERENCES exams(exam_id) ON DELETE CASCADE,
  FOREIGN KEY(provider_id) REFERENCES sso_providers(provider_id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_grade_sync_config_exam ON grade_sync_config(exam_id);
CREATE INDEX IF NOT EXISTS idx_grade_sync_config_provider ON grade_sync_config(provider_id);
CREATE INDEX IF NOT EXISTS idx_grade_sync_config_enabled ON grade_sync_config(sync_enabled);
