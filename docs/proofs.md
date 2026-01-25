# Proofs (CDC-grade) — scripts reproductibles

## Commande unique (recommandée) : collecter + emballer les preuves

Après avoir exécuté les scripts de validation (charge, restore drill, checklists sécurité), lance :

- `bash scripts/collect_proofs.sh`

Cela crée automatiquement :
- un dossier daté `artifacts/proofs/YYYYMMDD_HHMM/` (outputs + configs + snapshot environnement + rapports à remplir)
- un manifeste `MANIFEST.json` (sha256 de chaque fichier)
- un bundle final `artifacts/proofs_bundle_YYYYMMDD_HHMM.zip`

> Windows : utiliser `powershell -ExecutionPolicy Bypass -File scripts/collect_proofs.ps1`

⚠️ **Sensibilité** : le bundle copie les `config/*.toml` (pouvant contenir des secrets). Traiter `artifacts/proofs_bundle_*.zip` comme un artefact **confidentiel** (stockage chiffré / accès restreint), ou redacter/rotater les secrets avant partage externe.


## Performance + métriques

Commande :

- `bash scripts/run_perf.sh`

Ce que ça prouve :

- Le test de charge k6 `k6/load_exam_1000.js` applique des thresholds chiffrés (SLO) et **échoue** si p95/p99/erreurs dépassent les budgets.
- Un échantillon `/metrics` est capturé pour vérifier que les séries `qcm_*` existent et évoluent.

Artefacts produits :

- `artifacts/perf/k6_summary.txt`
- `artifacts/perf/k6_summary.json`
- `artifacts/perf/metrics_sample.txt`

## Anti-fuite (EXAM)

Commande :

- `powershell -ExecutionPolicy Bypass -File scripts/tests/no_answers_leak.ps1 -BaseUrl http://127.0.0.1:3000`

Ce que ça prouve :

- Les endpoints EXAM testés (`/public/exams`, `/exam/*/preopen`, `/exam/*/ready`, `/exam/*/unlock_window`, `/exam/*/item`)
  ne contiennent **jamais** les clés interdites : `correct`, `explanation`, `answer`, `solution`.
- Échec (exit code ≠ 0) si une fuite est détectée.

## Offline ⇒ LOCKDOWN (serveur autoritaire)

Commande :

- `powershell -ExecutionPolicy Bypass -File scripts/tests/offline_lockdown_server.ps1 -BaseUrl http://127.0.0.1:3000`

Ce que ça prouve :

- Le serveur déclenche un `423 locked_down` dès perte de liveness, et le client purge/bloque (invariant CDC).

## Rejeu / idempotence (serveur)

Commande :

- `cargo test -q`

Ce que ça prouve :

- Les tests d’intégration couvrent le rejeu (idempotency table) et les transitions d’état sans double-écriture après ACK.
