-- 0005_audit_chain_state.sql - store audit chain head hash (append-only)
PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS audit_chain_state(
  id INTEGER PRIMARY KEY CHECK(id=1),
  head_hash BLOB NOT NULL
);

-- Initialize head from audit_log if not present.
INSERT INTO audit_chain_state(id, head_hash)
SELECT 1,
       COALESCE((SELECT event_hash FROM audit_log ORDER BY seq DESC LIMIT 1), zeroblob(32))
WHERE NOT EXISTS (SELECT 1 FROM audit_chain_state WHERE id=1);
