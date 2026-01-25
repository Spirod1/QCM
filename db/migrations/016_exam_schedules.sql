CREATE TABLE IF NOT EXISTS exam_schedules (
    schedule_id TEXT PRIMARY KEY,
    exam_version_id TEXT NOT NULL,
    start_datetime_ms INTEGER NOT NULL,
    end_datetime_ms INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL,
    lobby_minutes INTEGER DEFAULT 10,
    late_join_minutes INTEGER DEFAULT 15,
    created_by INTEGER NOT NULL,
    created_at_ms INTEGER NOT NULL,
    FOREIGN KEY (exam_version_id) REFERENCES exam_versions(exam_version_id),
    FOREIGN KEY (created_by) REFERENCES users(user_id)
);

CREATE INDEX IF NOT EXISTS idx_schedule_exam ON exam_schedules(exam_version_id);
CREATE INDEX IF NOT EXISTS idx_schedule_start ON exam_schedules(start_datetime_ms);
