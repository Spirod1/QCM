# Perf — objectif 2000 connexions sur Raspberry (SSD logs + tout en RAM)

## Contexte et objectif

Objectif d’exploitation : **Raspberry (multi-cœur) + SSD** (pour logs / WAL) avec un serveur qui garde **le chemin critique “EXAM” en RAM** autant que possible, et qui tient **≈ 2000 connexions simultanées** sans “lag” perceptible.

Le CDC impose explicitement un départ simultané **sans file d’attente** et une préparation serveur “tout en RAM”, afin que l’heure H se résume à armer les tentatives et délivrer les premiers jetons de déverrouillage (pas de travail lourd au départ). *(CDC §7)*

## Pourquoi le « thundering herd » est dangereux

À l’heure H (ou après un reconnect massif), **tous les clients ont tendance à faire la même chose au même moment** :

- `ready` / `unlock_window` en rafale (burst)
- puis **heartbeats périodiques** (souvent alignés : toutes les 1s, exactement sur les mêmes “ticks”)
- et des autosaves corrélés à des interactions (un clic = un POST), qui peuvent aussi se regrouper

Le risque principal sur Raspberry n’est pas “le CPU pur”, mais une combinaison :

1. **Pics de concurrence** : 2000 requêtes arrivant au même instant → files d’attente Tokio/Axum + contention (locks/shards) + inflation p99.
2. **I/O durables trop fréquentes** : si chaque heartbeat implique un write + flush/sync, le SSD (et surtout le chemin fsync) devient le goulot (p99 explose), ce qui amplifie la perception de lag et peut déclencher des faux positifs côté liveness.

Le CDC demande de batcher les écritures persistantes, shard l’état en RAM et éviter les opérations bloquantes sur le chemin critique. *(CDC §7 + §18)*

## Pourquoi l’optimisation se fait par jitter + batching (et pas ASM)

Le CDC autorise C/ASM **uniquement sur des hot-paths mesurés** (par ex. parsing/structures/crypto), mais **le “thundering herd” est un problème de synchronisation et d’I/O**, pas une boucle CPU à micro-optimiser.

Les deux leviers “NASA-grade” efficaces ici :

### 1) Jitter (désaligner les ticks)
But : casser l’alignement temporel.

- Au lieu de `t = n * interval`, introduire un **décalage pseudo-aléatoire stable** par tentative (ex. ±10–20%).
- Conserver les invariants de liveness : le serveur doit toujours juger l’absence de heartbeat selon l’**horloge serveur**, avec des seuils qui intègrent la marge (jitter + réseau). *(CDC §11–12)*

Effet : au lieu de 2000 heartbeats “à la même milliseconde”, on obtient une distribution “étalée” dans la seconde → baisse drastique du p99 et des files.

### 2) Batching (amortir la durabilité des heartbeats)
But : réduire les fsync/checkpoints trop fréquents.

- Les heartbeats sont des signaux de liveness/intégrité ; leur **durabilité stricte** n’a pas la même criticité qu’un scellage final.
- Le CDC autorise des stratégies de batch **à condition** de ne jamais compromettre les invariants annoncés, et d’expliciter le contrat de perte acceptable. *(CDC §23 + §32)*

Effet : en charge, on passe d’un « flush par heartbeat » à un « flush périodique » (ou “none”) **sans toucher** aux ACK critiques.




#### Implémentation côté serveur : modes `cdc.durability.heartbeat_durable_mode`

Le serveur supporte trois modes, **sans changer le comportement par défaut** (`immediate`) :

- **`immediate` (défaut)** : chaque heartbeat met à jour la DB (durable) — comportement historique.
- **`batch`** : chaque heartbeat met à jour une **map en RAM** (`attempt_id → last_seen_ms / last_ack_seq / offline_budget_ms + dirty`), puis une tâche Tokio flush en DB toutes `heartbeat_flush_interval_ms` (1 transaction).
- **`none`** : chaque heartbeat met à jour **uniquement la RAM** ; la DB n’est flushée que lors des **points clés** (autosave, transitions, seal/submit), en best-effort.

Notes :
- La détection de perte de liveness / lockdown reste **serveur‑autoritative** et s’appuie sur l’état RAM quand il est plus frais, tout en rendant le **LOCKDOWN durable** immédiatement (évènement rare, invariant sécurité).
- Les ACK critiques **ne changent pas** : seal/submit reste durable (et autosave reste durable par défaut via `cdc.durability.autosave_ack_requires_durable`).





#### Heartbeat : éviter l'idempotency DB (toxic à 2000 clients)

**Problème :** si le heartbeat passe par l'idempotency en DB (table `idempotency`), on crée **une ligne durable par requête**.
À 2000 clients avec un heartbeat ~1s, cela génère **des milliers d'écritures/secondes** (WAL + index + fsync), ce qui :
- use le SSD (write amplification),
- augmente la latence des transactions critiques (submit/seal),
- dégrade la stabilité sous “thundering herd”.

**Solution Step24e :** le endpoint `/exam/.../heartbeat` n'utilise plus `mutate_idempotent(...)`.
À la place, il conserve l'anti‑rejeu strict (HMAC + seq monotone), et implémente une **idempotency RAM‑only** :

- **Mini-cache RAM TTL 30s** : clé `(attempt_id, seq) → dernière HeartbeatResponse`.
- En cas de **retry** (même `seq`) : renvoi de la **dernière réponse** sans écrire en DB.
- Les endpoints à ACK fort (**autosave / unlock_window / seal**) **restent inchangés** et conservent l'idempotency DB (invariant “ACK ⇒ durable”).

Notes :
- Le cache TTL est purgé périodiquement (GC léger) pour éviter la croissance non bornée.
- La logique de **LOCKDOWN / liveness** ne change pas ; le heartbeat continue de “toucher” liveness, mais sans générer de bruit durable inutile.


#### Watchdog offline : source RAM-first

Le **watchdog serveur** (tâche périodique qui bascule une tentative en `LOCKDOWN` si elle devient offline) doit utiliser `last_seen_ms` **depuis la RAM en priorité** (map `heartbeat_ram`).

- Si l’entrée RAM existe : **RAM = source de vérité** (indispensable en modes `batch`/`none` où la DB peut être volontairement en retard).
- Si l’entrée RAM n’existe pas (ex. **reboot**) : fallback sur `attempts.last_seen_ms` en base.

Dès qu’un heartbeat est reçu, l’entrée RAM est créée/rafraîchie et devient immédiatement la référence pour le watchdog.

## Invariants CDC non négociables (à préserver)

- **Scellage / submit** : **ACK ⇒ durable** (zéro perte après ACK). *(CDC §23 + §32 — “jamais négociable”)*
- **Autosave** : par défaut, conserver **ACK ⇒ durable** (le CDC autorise un compromis uniquement s’il est explicite, chiffré, et avec garde-fous). *(CDC §23 + §32)*
- **Offline / perte de liveness** : purge UI + caches, écran bloquant, reprise uniquement après validation serveur, temps officiel serveur qui continue. *(CDC §12)*

Ce document ne propose **aucun changement de comportement** : il explique pourquoi la “préparation perf” passe par des *knobs* de config (jitter/batching) et non par des optimisations bas niveau.

## Paramètres de configuration (Step24a : exposition + doc)

Ces paramètres existent pour permettre des profils “Raspberry 2000” **sans changer les valeurs par défaut**.

### `[cdc.runtime]`
- `heartbeat_interval_ms` (défaut **1000**) : période de tick heartbeat côté client.
- `offline_grace_ms` : grâce/timeout réseau client (pour décider “hors ligne”).

### `[cdc.durability]`
- `heartbeat_durable_mode` (défaut **immediate**) : `immediate | batch | none`
  - `immediate` : comportement conservateur (écriture durable au fil de l’eau).
  - `batch` : amortir les flush via `heartbeat_flush_interval_ms`.
  - `none` : ne pas persister les heartbeats (signal in-memory uniquement).
- `heartbeat_flush_interval_ms` : intervalle de flush quand `batch`.

## Plan de validation perf (à faire quand vous pouvez runner)

- Test “burst départ” + “steady state” + “soak” conformément au CDC (charge décrite opérationnellement : période heartbeat, autosave, etc.). *(CDC §22–23)*
- Utiliser les SLO existants (`docs/perf_slo.md`) comme base, puis ajouter un profil **2000 VU** (k6) avec jitter simulé.



## Autosave group-commit

Objectif : réduire fortement la contention et le coût I/O des **autosaves** sous pic (2000 clients) en regroupant plusieurs autosaves dans **une seule transaction durable**.

- Activable via `[cdc.durability].autosave_group_commit_enabled = true` (désactivé par défaut).
- Writer queue RAM + fenêtre `autosave_group_commit_window_ms` (défaut 15ms) + cap `autosave_group_commit_max_batch`.
- **ACK ⇒ durable** : l’ACK est renvoyé uniquement après commit du batch (invariant CDC préservé).

Backpressure :
- queue bornée (`autosave_group_commit_max_queue`) ;
- si pleine ⇒ **503 server_busy** + `retry_after_ms`, le client doit retry.

Voir : `docs/perf-autosave-group-commit.md`.



## Autosave : group-commit (writer queue)

Après la réduction du coût heartbeat (jitter + RAM-first + flush batch), **autosave** devient typiquement le second coût majeur : chaque autosave doit respecter le contrat CDC “ACK ⇒ durable” (écritures persistantes + commit).

Le mode **group-commit** (désactivé par défaut) regroupe plusieurs autosaves reçus dans une fenêtre courte (ex. 15ms) en **une seule transaction durable** :

- baisse drastique du nombre de commits/fsync,
- meilleure stabilité p95/p99 en charge,
- backpressure explicite si le serveur est saturé (HTTP 503 + retry).

### Activation recommandée Raspberry

Dans `[cdc.durability]` :

- `autosave_group_commit_enabled = true`
- `autosave_group_commit_window_ms = 15` (typ. 10–25ms)
- `autosave_group_commit_max_batch = 200`
- `autosave_group_commit_max_queue = 5000` (cap de backpressure)

> Rollback instantané : remettre `autosave_group_commit_enabled = false` (retour à 1 transaction durable par autosave).

### Observabilité minimale

Surveillez :

- `qcm_autosave_gc_queue_depth` : si elle monte durablement → writer/DB saturés.
- `qcm_autosave_gc_rejected_full_total` : hausse = backpressure active (503).
- `qcm_autosave_gc_batch_size` : doit augmenter en pic (batching effectif).
- `qcm_autosave_gc_batch_tx_ms` : dérive = contention DB / I/O durable.

Voir aussi `docs/perf-autosave-group-commit.md`.
