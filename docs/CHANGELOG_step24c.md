# CHANGELOG — Step24c — Perf: Server Heartbeat RAM-first (batch/none)

## Objectif

Implémenter `cdc.durability.heartbeat_durable_mode` côté serveur pour réduire les écritures durables “par tick” en charge (≈2000 connexions), sans modifier le comportement par défaut (`immediate`).

## Résumé

- **Ajout d’un état heartbeat en RAM** (map `attempt_id → last_seen_ms / last_ack_seq / offline_budget_ms + dirty + last_flush_ms`) partagé dans `AppState`.
- **Mode `immediate` (défaut)** : comportement inchangé, update DB durable à chaque heartbeat.
- **Mode `batch`** : update RAM à chaque heartbeat, flush DB périodique (`heartbeat_flush_interval_ms`) en **1 transaction**.
- **Mode `none`** : update RAM uniquement, flush best-effort sur points clés (autosave / unlock_window / seal).

## Fichiers modifiés

- `Cargo.toml` — ajout dépendance `dashmap`.
- `src/state.rs` — `HeartbeatRamEntry`, map RAM + tâche Tokio de flush DB (mode batch).
- `src/main.rs` — spawn conditionnel du flusher (mode batch uniquement).
- `src/exam.rs` — liveness “RAM-first” en batch/none, heartbeat: anti-replay basé sur DB∪RAM, update DB conditionnelle selon mode, flush best-effort aux points clés.
- `docs/perf-2000-raspberry.md` — doc mise à jour (modes serveur).

## Invariants

- Aucun changement des invariants CDC “ACK ⇒ durable” pour **seal/submit** (et autosave par défaut).
- Le **LOCKDOWN** reste durable immédiatement dès dépassement des seuils liveness.
