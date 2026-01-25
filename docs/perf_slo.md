# Performance SLO (CDC-grade) — QCM Platform

## 3.1 Environnement de test

- CPU/RAM/OS : **capturé automatiquement** par `scripts/collect_proofs.sh` dans `artifacts/proofs/<YYYYMMDD_HHMM>/env_snapshot.txt`.

  - Méthode recommandée : exécuter les scripts de perf, puis `bash scripts/collect_proofs.sh` et copier-coller les sections pertinentes dans le rapport de charge.
  - Snapshot manuel (si nécessaire) :
    - Linux/Raspberry : `uname -a; lscpu; free -h; df -h; cat /proc/cpuinfo; cat /proc/meminfo`
    - Windows (PowerShell) : `Get-ComputerInfo; Get-CimInstance Win32_Processor; Get-CimInstance Win32_ComputerSystem | Select TotalPhysicalMemory; Get-PSDrive -PSProvider FileSystem`
- Serveur : `cargo build --release` (profil release LTO fat / strip / panic abort)
- Lancement serveur (exemple) :
  - `./target/release/qcm_server serve --config config/dev.toml`
- Config liveness utilisée :
  - `liveness_offline_continuous_ms = 12000`
  - `liveness_offline_budget_ms = 20000`
  - `liveness_budget_window_ms = 60000`
- Base SQLite : fichier sur disque local (pas en RAM).

## 3.2 SLO (k6 thresholds)

Les seuils ci-dessous sont **non négociables** dans `k6/load_exam_1000.js` :

- `POST /exam/heartbeat` : p95 < 30ms, p99 < 80ms
- `POST /exam/unlock_window` : p95 < 80ms, p99 < 180ms
- `GET /exam/item` : p95 < 50ms, p99 < 120ms
- `POST /exam/submit` : p95 < 100ms, p99 < 220ms
- taux d’erreur (status >= 400 hors 409/423 attendus) < 0.1%
- `http_req_failed` < 0.1%
- `423 locked_down` < 1% (réseau stable)

## 3.3 Bottleneck observé (si SLO non tenus)

Si une machine ne tient pas les SLO, **ne pas assouplir** les chiffres au hasard.
Renseigner ici le bottleneck (DB / CPU / contention locks / IO), puis appliquer un patch d’optimisation **sans casser le CDC**.
