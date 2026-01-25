# CHANGELOG — Step24e — Perf: Heartbeat sans idempotency DB (cache RAM TTL)

## Objectif

Empêcher l’endpoint **heartbeat** de créer une écriture durable d’idempotency en base **à chaque requête** (toxique à ~2000 clients), tout en conservant :
- l’anti‑rejeu (HMAC + `seq` monotone),
- le format de réponse heartbeat,
- l’idempotency DB sur les endpoints critiques (autosave / unlock_window / seal).

## Résumé

- `/exam/.../heartbeat` **ne passe plus** par `mutate_idempotent(...)` (plus de lignes `idempotency` par tick).
- Idempotency heartbeat **RAM‑only** via mini‑cache TTL **30s** : clé `(attempt_id, seq) → dernière HeartbeatResponse`.
  - si **retry** (même `seq`) : renvoi de la **dernière réponse** (cache), sans écriture DB.
- Les endpoints `autosave`, `unlock_window`, `seal` restent **inchangés** et conservent l’idempotency DB (invariant “ACK ⇒ durable”).

## Détails techniques

- Ajout dans `AppState` :
  - `heartbeat_idem` (DashMap) : cache des réponses heartbeat (TTL 30s)
  - GC léger (tâche Tokio) pour éviction des entrées expirées.
- Le check `seq` reste strict :
  - `seq < last_ack` ⇒ **409**
  - `seq == last_ack` ⇒ retour cache (idempotent) après validation HMAC
  - `seq > last_ack` ⇒ traitement normal + mise en cache de la réponse

## Fichiers modifiés

- `src/exam.rs` — heartbeat : suppression idempotency DB, ajout cache RAM TTL (retry par `seq`).
- `src/state.rs` — `AppState` : ajout `heartbeat_idem` + GC task, init `heartbeat_ram`/`heartbeat_idem`.
- `src/main.rs` — spawn GC heartbeat cache.
- `docs/perf-2000-raspberry.md` — section “Heartbeat : éviter l'idempotency DB (cache RAM TTL 30s)”.
