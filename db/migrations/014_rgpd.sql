-- 0014_rgpd.sql - RGPD minimal opérationnel (pseudonymisation + champs)
PRAGMA foreign_keys = ON;

-- NOTE: la base possède déjà users.disabled (migration 0012). Ici on ajoute des champs
-- RGPD dédiés, et on maintient la compat en gardant disabled comme source de vérité runtime.

ALTER TABLE users ADD COLUMN anonymized_at_ms INTEGER;
ALTER TABLE users ADD COLUMN pseudonym TEXT;
ALTER TABLE users ADD COLUMN is_disabled INTEGER NOT NULL DEFAULT 0;

-- Backfill best-effort depuis users.disabled (v1).
UPDATE users SET is_disabled = 1 WHERE is_disabled = 0 AND disabled = 1;
