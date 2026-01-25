# CHANGELOG — Step20 (RGPD opérationnel minimal)

## Ajouts
- Config `[rgpd]` (rétention + autorisations RGPD) dans `config/config.toml`.
- Parsing `RgpdConfig` dans `src/config.rs` (defaults sûrs, compat si section absente).
- Migration DB `db/migrations/014_rgpd.sql` : champs utilisateurs RGPD (`anonymized_at_ms`, `pseudonym`, `is_disabled` + backfill).
- CLI : `qcm_server admin rgpd ...`
  - `export-user`
  - `pseudonymize-user`
  - `delete-user` (HARD DELETE, désactivé par défaut)
  - `purge-retention` (+ `--dry-run`)
- Audit : chaque commande RGPD écrit un événement dans `audit_log` (chaîne append-only).
- Doc : `docs/rgpd.md`.

## Fixes (compile blockers évidents)
- `src/auth.rs` : correction typo `cookie_same_sitee` → `cookie_same_site`.
- `src/db.rs` : `run_migrations` utilise la bonne connexion (`c.execute(...)`).

## Notes
- EXAM / TRAINING / Admin / Grader : inchangés fonctionnellement (aucune nouvelle API HTTP).
- Purge `audit_log` : non implémentée en v1 (chaîne chaînée cryptographiquement) — documenté.
