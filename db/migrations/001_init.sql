-- 0001_init.sql - QCM Platform v1
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS schema_migrations(
  version TEXT PRIMARY KEY,
  applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS users(
  user_id INTEGER PRIMARY KEY AUTOINCREMENT,
  username TEXT NOT NULL UNIQUE,
  role TEXT NOT NULL CHECK(role IN ('admin','grader','student')),
  pw_hash TEXT NOT NULL,
  user_storage_ns TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions(
  session_id TEXT PRIMARY KEY,
  user_id INTEGER NOT NULL,
  csrf_token TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  expires_at_ms INTEGER NOT NULL,
  last_seen_ms INTEGER NOT NULL,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS exams(
  exam_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  duration_ms INTEGER NOT NULL,
  question_order_random INTEGER NOT NULL DEFAULT 1,
  draft_json TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS exam_versions(
  exam_version_id TEXT PRIMARY KEY,
  exam_id TEXT NOT NULL,
  version_num INTEGER NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('PREOPEN','ARMED','RUNNING','CLOSED')),
  incident_mode INTEGER NOT NULL DEFAULT 0,
  title TEXT NOT NULL,
  duration_ms INTEGER NOT NULL,
  question_order_random INTEGER NOT NULL DEFAULT 1,
  window_size INTEGER NOT NULL,
  score_visible_to_student INTEGER NOT NULL DEFAULT 0,
  created_at_ms INTEGER NOT NULL,
  published_by_user_id INTEGER NOT NULL,
  FOREIGN KEY(exam_id) REFERENCES exams(exam_id) ON DELETE RESTRICT,
  FOREIGN KEY(published_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS questions(
  question_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  qtype TEXT NOT NULL CHECK(qtype IN ('SCQ','MCQ','TF')),
  stem TEXT NOT NULL,
  choices_json TEXT NOT NULL,
  answer_json TEXT NOT NULL,
  explanation TEXT,
  tags_json TEXT NOT NULL,
  weight_milli INTEGER NOT NULL CHECK(weight_milli BETWEEN 1000 AND 100000),
  position INTEGER NOT NULL,
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_questions_exam ON questions(exam_version_id, position);

CREATE TABLE IF NOT EXISTS attempts(
  attempt_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  user_id INTEGER NOT NULL,
  state TEXT NOT NULL CHECK(state IN ('PREOPEN','ACTIVE','LOCKDOWN','SEALED','AUTO_SEALED')),
  created_at_ms INTEGER NOT NULL,
  started_at_ms INTEGER,
  sealed_at_ms INTEGER,
  sealed_reason TEXT,
  attempt_seed_b64 TEXT NOT NULL,
  writer_token TEXT,
  writer_token_issued_at_ms INTEGER,
  last_client_seq INTEGER NOT NULL DEFAULT 0,
  last_server_ack_seq INTEGER NOT NULL DEFAULT 0,
  last_heartbeat_at_ms INTEGER,
  max_progress INTEGER NOT NULL DEFAULT -1,
  violations INTEGER NOT NULL DEFAULT 0,
  question_order_json TEXT NOT NULL,
  choice_order_json TEXT NOT NULL,
  pack_path TEXT,
  pack_sha256_b64 TEXT,
  current_grade_revision INTEGER NOT NULL DEFAULT 0,
  answers_commitment_sha256_b64 TEXT,
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE RESTRICT,
  FOREIGN KEY(user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

-- single active attempt per user + exam_version
CREATE UNIQUE INDEX IF NOT EXISTS ux_active_attempt ON attempts(user_id, exam_version_id)
WHERE state IN ('PREOPEN','ACTIVE','LOCKDOWN');

CREATE INDEX IF NOT EXISTS idx_attempts_exam ON attempts(exam_version_id, state);

CREATE TABLE IF NOT EXISTS attempt_answers(
  attempt_id TEXT NOT NULL,
  question_index INTEGER NOT NULL,
  answer_json TEXT NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  PRIMARY KEY (attempt_id, question_index),
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS attempt_events(
  event_id TEXT PRIMARY KEY,
  attempt_id TEXT NOT NULL,
  ts_ms INTEGER NOT NULL,
  kind TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_attempt_events_attempt ON attempt_events(attempt_id, ts_ms);

CREATE TABLE IF NOT EXISTS attempt_seal_receipts(
  attempt_id TEXT NOT NULL UNIQUE,
  receipt_v INTEGER NOT NULL,
  kid TEXT NOT NULL,
  payload_b64 TEXT NOT NULL,
  sig_b64 TEXT NOT NULL,
  created_at_ms INTEGER NOT NULL,
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS attempt_grades(
  attempt_id TEXT NOT NULL,
  revision_id INTEGER NOT NULL,
  score_total_milli INTEGER NOT NULL,
  score_max_milli INTEGER NOT NULL,
  percent_x10 INTEGER NOT NULL,
  computed_at_ms INTEGER NOT NULL,
  algo_version TEXT NOT NULL,
  inputs_hash_b64 TEXT NOT NULL,
  PRIMARY KEY (revision_id, attempt_id),
  FOREIGN KEY(attempt_id) REFERENCES attempts(attempt_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS regrade_runs(
  run_id TEXT PRIMARY KEY,
  exam_version_id TEXT NOT NULL,
  revision_id INTEGER NOT NULL,
  started_at_ms INTEGER NOT NULL,
  finished_at_ms INTEGER,
  status TEXT NOT NULL CHECK(status IN ('RUNNING','DONE','FAILED')),
  summary_json TEXT NOT NULL,
  receipt_payload_b64 TEXT,
  receipt_sig_b64 TEXT,
  kid TEXT,
  FOREIGN KEY(exam_version_id) REFERENCES exam_versions(exam_version_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS allowlist_images(
  host TEXT PRIMARY KEY,
  created_at_ms INTEGER NOT NULL,
  created_by_user_id INTEGER NOT NULL,
  FOREIGN KEY(created_by_user_id) REFERENCES users(user_id) ON DELETE RESTRICT
);

CREATE TABLE IF NOT EXISTS audit_log(
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL UNIQUE,
  ts_ms INTEGER NOT NULL,
  actor_user_id INTEGER,
  actor_role TEXT,
  request_id TEXT NOT NULL,
  action TEXT NOT NULL,
  entity_type TEXT,
  entity_id TEXT,
  data_json TEXT NOT NULL,
  prev_hash BLOB,
  event_hash BLOB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_ts ON audit_log(ts_ms);
