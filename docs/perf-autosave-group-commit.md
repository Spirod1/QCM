# Perf — Autosave group-commit (writer queue)

## Pourquoi autosave est un coût majeur

Après le **heartbeat**, les écritures **autosave** sont la source la plus fréquente de contention DB en EXAM : chaque autosave implique des `UPDATE/INSERT` et (par contrat CDC) un **ACK qui doit être durable** (par défaut), ce qui force des commits fréquents.

Avec 2000 clients, des autosaves “alignées” (même seconde / même interaction) peuvent provoquer :
- contention sur la DB (verrous + latence),
- pics d’I/O (fsync/commit trop fréquents),
- dégradation p95/p99 (effet “thundering herd” côté écritures, même si le heartbeat est étalé).

## Principe : file d’écriture + fenêtre de batching (15ms)

Quand `autosave_group_commit_enabled=true` :
1. Le handler `/exam/{exam_version_id}/autosave` valide **auth/seq/HMAC/liveness** comme avant (fail‑closed).
2. Il envoie un `AutosaveJob` dans une **queue RAM** (bounded).
3. Une tâche `autosave_writer` :
   - attend 1 job,
   - collecte d’autres jobs pendant `autosave_group_commit_window_ms` (défaut 15ms) ou jusqu’à `autosave_group_commit_max_batch`,
   - exécute **1 seule transaction durable** et applique les autosaves en série,
   - commit,
   - répond aux requêtes (oneshot).

**Propriété clé** : l’ACK est renvoyé **après** commit ⇒ durable.

## Paramètres de configuration

Dans `[cdc.durability]` :

- `autosave_group_commit_enabled` (bool, défaut `false`)  
  Active la queue + group commit.

- `autosave_group_commit_window_ms` (u64, défaut `15`)  
  Fenêtre de collecte (typ. 10–25ms).

- `autosave_group_commit_max_batch` (u64, défaut `200`)  
  Cap sécurité : limite d’écritures par transaction.

- `autosave_group_commit_max_queue` (u64, défaut `5000`)  
  Cap de queue (backpressure).

## Backpressure (CDC‑grade)

Si la queue est pleine, l’autosave est refusé avec **HTTP 503** (`server_busy`) + `retry_after_ms`.
Le client doit **retenter**. Le contrat d’idempotency reste valide (request_id + seq).

> Note : si un client génère un `x-request-id` différent à chaque retry, l’idempotency ne peut pas “coller” les retries. Ce n’est pas une perte de sécurité, mais c’est moins optimal. L’idéal est de garder le même request_id tant que le retry concerne la même tentative d’autosave.


## Métriques (Prometheus)

Le group-commit autosave expose des métriques dédiées (toutes **sans labels** pour éviter la cardinalité) :

- `qcm_autosave_gc_enqueued_total` : autosaves acceptés dans la queue.
- `qcm_autosave_gc_rejected_full_total` : autosaves refusés par **backpressure** (HTTP 503).
- `qcm_autosave_gc_batches_total` : nombre de transactions batch exécutées par le writer.
- `qcm_autosave_gc_batch_size` (histogram) : taille des batches (nombre de jobs par transaction).
- `qcm_autosave_gc_batch_tx_ms` (histogram) : durée wall-clock de la transaction batch (begin→commit), en millisecondes.
- `qcm_autosave_gc_queue_depth` (gauge) : profondeur approximative (enqueued - completed).

### Comment interpréter

- **Queue depth** :
  - stable proche de 0 → le writer suit le rythme.
  - augmente puis redescend → pic absorbé (comportement attendu).
  - monte en continu → saturation (writer/DB trop lents vs arrivée).

- **Batch size** :
  - ~1 sous faible charge → normal.
  - >1 en pic → le batching fonctionne.
  - reste ~1 même en pic → fenêtre trop courte ou arrivée trop “sparse”.

- **Batch tx ms** :
  - la dérive p95/p99 indique contention DB / I/O durable (fsync) ; à corréler avec `qcm_db_tx_duration_seconds{kind="autosave"}`.

### Signes de saturation (à traiter)

- `qcm_autosave_gc_queue_depth` qui grimpe durablement
- hausse de `qcm_autosave_gc_rejected_full_total` (clients reçoivent 503)
- `qcm_autosave_gc_batch_tx_ms` qui augmente fortement (I/O / WAL / SSD / locks)

Action immédiate “safe” : augmenter légèrement `autosave_group_commit_window_ms` (ex. 15→25ms) et/ou vérifier la config WAL/SSD ; rollback possible en désactivant le flag.


## Rollback

Désactiver `autosave_group_commit_enabled` (retour au comportement legacy : 1 transaction durable par autosave).

## Client — Retry avec request-id stable (Step27)

Quand la queue autosave est pleine, le serveur peut répondre **503** (`server_busy`). Pour éviter l’amplification de charge, le client doit :

- réutiliser le même `x-request-id` tant que l’autosave n’est pas ACK,
- conserver **(client_seq, client_now_ms, answers)** immuables pendant les retries,
- appliquer un backoff exponentiel (cap 10s) + jitter,
- n’afficher qu’un statut minimal (« Serveur occupé, nouvelle tentative… »).

Sans `x-request-id` stable, chaque retry devient une nouvelle mutation (et une nouvelle entrée d’idempotency) : c’est exactement ce qu’on veut éviter pendant une saturation.

Voir aussi : `docs/autosave-retry-idempotency.md`.

