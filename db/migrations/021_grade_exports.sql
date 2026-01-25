-- 021_grade_exports.sql - Grade Export History

CREATE TABLE IF NOT EXISTS grade_exports(
  export_id TEXT PRIMARY KEY,
  exam_id TEXT NOT NULL,
  exam_version_id TEXT,
  format TEXT NOT NULL CHECK(format IN ('JSON', 'CSV', 'XML')),
  scale TEXT NOT NULL CHECK(scale IN ('french_20', 'letter', 'ects', 'percentage')),
  exported_by_user_id INTEGER NOT NULL,
  student_count INTEGER NOT NULL,
  file_size_bytes INTEGER,
  created_at_ms INTEGER NOT NULL,
  FOREIGN KEY(exam_id) REFERENCES exams(exam_id) ON DELETE CASCADE,
  FOREIGN KEY(exported_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_grade_exports_exam ON grade_exports(exam_id);
CREATE INDEX IF NOT EXISTS idx_grade_exports_created ON grade_exports(created_at_ms);
