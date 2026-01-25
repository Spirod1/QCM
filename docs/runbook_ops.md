# Runbook Ops (CDC-grade)

## Supervision

### /healthz
- Toujours 200 si le process tourne.
- JSON: `{"status":"ok","server_time_ms":...}`
- Cache-Control: `no-store`

### /readyz
- 200 si DB accessible (probe `SELECT 1`).
- 503 sinon (erreur normalisée).
- Cache-Control: `no-store`

Commandes rapides :
```bash
curl -fsS http://127.0.0.1:3000/healthz
curl -fsS http://127.0.0.1:3000/readyz
```

## Freeze anti-redémarrage (avant examen)

### Activer le freeze
```bash
./target/release/qcm_server --config config/config.toml admin freeze on
```

### Vérifier
```bash
./target/release/qcm_server --config config/config.toml admin freeze status
```

### Désactiver (après examen / maintenance)
```bash
./target/release/qcm_server --config config/config.toml admin freeze off
```

### Gating au démarrage
- Si le fichier freeze existe, `serve` refuse de démarrer (exit 78) sauf `--override-freeze`.
- `--override-freeze` **uniquement** pour maintenance contrôlée / restore drills.

## Incidents : latences / SQLITE_BUSY / p99

Regarder `/metrics` :

- `qcm_http_requests_total{status_class="5xx"}`
- `qcm_http_request_duration_seconds{route="/exam/submit"}` (histogram)
- `qcm_db_tx_total{outcome="err"}`
- `qcm_db_tx_duration_seconds{kind="submit|unlock|heartbeat|seal|audit|idempotency"}`

Checklist :
1) Vérifier charge CPU / IO disque.
2) Vérifier que SQLite est en WAL + synchronous=FULL (log au boot).
3) Si `SQLITE_BUSY` augmente : identifier contention (beaucoup de commits) → réduire batch autosave (si config) / vérifier stockage.
4) Vérifier que des sauvegardes ne tournent pas pendant l’examen (backup refuse si tentatives actives).


## Mode dégradé (overload / admission control)

Objectif : protéger **EXAM** (heartbeat/unlock/autosave/seal) quand la machine est sous pression en rejetant d’abord le non‑critique.

Voir : `docs/ops/overload-mode.md`.

Signaux :
- `qcm_overload_degraded_state` (0/1)
- `qcm_overload_rejected_noncritical_total`

Comportement :
- En mode dégradé : endpoints non‑critiques (admin/grader/training/mfa) ⇒ `503` + `Retry-After`.
- Les endpoints EXAM restent servis en best‑effort.

Actions :
1) Stopper exports/analytics/regrade pendant l’examen.
2) Réduire `overload.max_inflight_non_critical` si nécessaire.
3) Prioriser la stabilité SQLite (IO) et la continuité EXAM.

## Backups (double) + restore drills

### Backup primaire
```bash
./target/release/qcm_server --config config/config.toml admin backup --out backups/qcm.sqlite
# écrit aussi: backups/qcm.sqlite.sha256
```

Par défaut, refuse si tentatives actives. Pour forcer :
```bash
./target/release/qcm_server --config config/config.toml admin backup --out backups/qcm.sqlite --force
```

### Backup secondaire (copie atomique)
```bash
scripts/backup_secondary_copy.sh backups/qcm.sqlite /mnt/secondary_backups
```

### Restore drill (à faire régulièrement)
```bash
# build release requis
scripts/restore_drill.sh config/config.toml 31999
```

Le drill :
- crée un backup primaire
- vérifie sha256
- restaure dans un dossier temporaire
- démarre un serveur sur un port alternatif
- appelle `/readyz` + `admin verify-db`
- stoppe le serveur
