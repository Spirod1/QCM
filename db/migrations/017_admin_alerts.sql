CREATE TABLE IF NOT EXISTS admin_alerts (
    alert_id TEXT PRIMARY KEY,
    attempt_id TEXT NOT NULL,
    alert_type TEXT NOT NULL,
    severity TEXT NOT NULL,
    data_json TEXT,
    created_at_ms INTEGER NOT NULL,
    acknowledged INTEGER DEFAULT 0,
    acknowledged_by INTEGER,
    acknowledged_at_ms INTEGER,
    FOREIGN KEY (attempt_id) REFERENCES attempts(attempt_id),
    FOREIGN KEY (acknowledged_by) REFERENCES users(user_id)
);

CREATE INDEX IF NOT EXISTS idx_alerts_unack ON admin_alerts(acknowledged, created_at_ms);
CREATE INDEX IF NOT EXISTS idx_alerts_severity ON admin_alerts(severity, created_at_ms);
CREATE INDEX IF NOT EXISTS idx_alerts_attempt ON admin_alerts(attempt_id);
