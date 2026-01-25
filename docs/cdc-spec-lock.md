# CDC Spec Lock — Config & contrats (Step16)

Cette étape rend **exécutables** (configurables + documentées) certaines exigences du CDC, **sans optimisation** et **sans changement de comportement par défaut**.

- Aucune règle de sécurité EXAM n’est modifiée (aucune bonne réponse côté client, scoring serveur, etc.).
- On ajoute une section `cdc` dans `config/config.toml` + parsing Rust + exposition JSON côté `/exam/:id/ready`.
- Le client JS lit `client_runtime` (fallback robuste si absent/invalide).

## Paramètres `config/config.toml`

### `[cdc]`

- `environment` *(string: "dev"|"staging"|"prod", default: "dev")*  
  Usage: affichage/diagnostic côté client (badge éventuel), logs.

### `[cdc.durability]`

- `seal_ack_requires_durable` *(bool, default: true)*  
  **Invariant CDC**: l’ACK de scellage (`/seal`) ne doit être envoyé **qu’après écriture durable**.

- `autosave_ack_requires_durable` *(bool, default: true)*  
  Par défaut, l’ACK d’autosave (`/autosave`) est durable pour rester compatible avec le comportement actuel.
  Objectif futur: permettre un mode « risk-bounded » explicitement configuré (étape perf), **sans toucher ici**.

- `heartbeat_durable_mode` *(string: "none"|"batch"|"immediate", default: "immediate")*  
  Contrat de durabilité du heartbeat:
  - `immediate`: chaque heartbeat est persisté avant ACK (comportement actuel attendu).
  - `batch`: les updates heartbeat peuvent être agrégées et flush périodiquement (scaling futur).
  - `none`: usage très particulier (à éviter en EXAM).

- `heartbeat_flush_interval_ms` *(u64, default: 10000)*  
  Utilisé **uniquement** si `heartbeat_durable_mode="batch"`.

### `[cdc.runtime]`

- `heartbeat_interval_ms` *(u64, default: 1000)*  
  Intervalle client pour `POST /heartbeat`. **Default = client existant** (évite tout changement).

- `offline_grace_ms` *(u64, default: 10000)*  
  Budget/timeout client avant de considérer la requête heartbeat perdue (utilisé comme timeout fetch côté client).

- `max_request_body_bytes` *(u64, default: 65536)*  
  Budget de payload côté client.  
  **Source of truth côté serveur**: `server.request_body_max_bytes` (limite réellement appliquée via `DefaultBodyLimit`).  
  Recommandation: garder ces deux valeurs synchronisées.

- `max_pack_bytes` *(u64, default: 16777216)*  
  Budget (contrat doc) de taille max du pack chiffré. **Non imposé** côté serveur à ce stade.

### `[cdc.slo]` (contrat / documentation)

Ces valeurs servent de **contrat SLO** et de base aux campagnes k6, sans mettre en place d’alerting complet à cette étape.

- `target_p95_ms_exam_heartbeat` *(u64, default: 30)*
- `target_p95_ms_exam_autosave` *(u64, default: 100)*
- `target_p95_ms_exam_seal` *(u64, default: 150)*
- `target_p99_ms_exam_any` *(u64, default: 220)*
- `max_5xx_rate` *(f64, default: 0.001 = 0.1%)*

## Contrat de durabilité (explicite)

- **Seal (`/seal`)**: ACK ⇒ durable (**non négociable**).
- **Autosave (`/autosave`)**: default durable (compat). Futur possible: mode « batch »/« risk-bounded » via config, après profiling.
- **Heartbeat (`/heartbeat`)**: mode par défaut `immediate` (compat). Futur possible `batch` avec `heartbeat_flush_interval_ms`.

> Cette étape **n’optimise pas encore**; elle rend l’optimisation possible **sans casser** EXAM/TRAINING/Admin/Grader.

## Exposition serveur → client (Step16)

Le serveur ajoute un objet optionnel `client_runtime` dans la réponse `POST /exam/:exam_version_id/ready`:

```json
{
  "client_runtime": {
    "heartbeat_interval_ms": 1000,
    "offline_grace_ms": 10000,
    "max_request_body_bytes": 65536,
    "environment": "dev"
  }
}
```

Le client:
- garde des **fallbacks** (1000 / 10000) si `client_runtime` est absent ou invalide;
- ne modifie pas les mécanismes anti-rejeu, HMAC, writer-token, ni la logique de lockdown.

