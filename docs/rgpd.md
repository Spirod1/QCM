# RGPD opérationnel (Step20)

Ce document décrit la couche RGPD minimale **exécutable** (CLI + DB + config) ajoutée au serveur, en conformité avec le CDC : **minimisation**, **rétention**, **droits d’accès/export**, **pseudonymisation** (préservant l’historique académique) et **traçabilité audit**.

> Portée : serveur Rust + base SQLite.  
> Hors portée (v1) : synchronisation multi-device, export/purge du stockage local navigateur (TRAINING local-first).

## Principes (CDC)

- **Minimisation** : les exports RGPD n’incluent jamais de secrets (hash de mot de passe, tokens, seeds, secrets serveur).
- **Preuves académiques** : les tentatives scellées et les *seal receipts* sont conservées (sauf hard delete explicitement autorisé).
- **Traçabilité** : chaque opération RGPD exécute une écriture dans `audit_log` (chaîne append-only).
- **Opérations** : uniquement via **CLI** (`qcm_server admin rgpd ...`), pas d’API HTTP nouvelle.

## Configuration (`config/config.toml`)

Section : `[rgpd]`

- `retention_attempts_days` *(default 365)*  
  Rétention des tentatives (`attempts`) purgées par la commande `purge-retention`.

- `retention_audit_days` *(default 365)*  
  Rétention théorique de l’audit. **v1 : non purgé automatiquement**, car `audit_log` est chaîné cryptographiquement (suppression = chaîne cassée).

- `allow_pseudonymization` *(default true)*  
  Autorise `pseudonymize-user`.

- `hard_delete_enabled` *(default false)*  
  **Doit rester false par défaut.** Condition nécessaire pour `delete-user`.

- `export_include_attempt_events` *(default false)*  
  Si `true`, l’export inclut une vue **minimisée** des `attempt_events` (sans `payload_json`) afin de réduire le risque de fuite.

- `export_include_seal_receipts` *(default true)*  
  Inclut les preuves de scellage (`attempt_seal_receipts`).

- `purge_only_sealed_attempts` *(default true)*  
  Ne purge que `state IN ('SEALED','AUTO_SEALED')` (évite toute tentative active).

## Données stockées (par table)

### Identité / sessions
- `users` : `username`, `role`, `created_at_ms`, (secrets : `pw_hash`), flags `disabled` (v1) + `is_disabled` (RGPD), champs RGPD `anonymized_at_ms`, `pseudonym`.
- `sessions` / `pre_mfa_sessions` : identifiants de session et CSRF (données sensibles, **jamais exportées**).

### Examen (preuves académiques)
- `attempts` : tentative (état, timestamps, références). Contient aussi des champs sensibles (seed/token) **exclus des exports**.
- `attempt_answers` : réponses (données pédagogiques).
- `attempt_events` : événements (intégrité / anti-triche). Export **minimisé** optionnel.
- `attempt_seal_receipts` : preuves cryptographiques de scellage (**exportées par défaut**).
- `attempt_grades` : résultats (score, révision, timestamp).

### Audit
- `audit_log` : journal append-only chaîné (prev_hash/event_hash).
- `audit_chain_state` : head hash.

### Training (serveur)
- `training_sessions`, `training_attempts`, `training_mistakes` : données training côté serveur (si utilisées).

### Training (navigateur, local-first)
- IndexedDB `qcm_training_*` : decks locaux + SRS (Step18).  
  **Le serveur ne contrôle pas** ce stockage. La suppression/clear doit être faite côté navigateur (voir “Limites”).

## Commandes CLI

Toutes les commandes écrivent un événement `audit_log` :
`rgpd_export_user`, `rgpd_pseudonymize_user`, `rgpd_delete_user`, `rgpd_purge_retention`.

### Export (droit d’accès)
```
qcm_server admin rgpd export-user --user-id 123 --out /path/export_123.json
```
- Produit un JSON pretty.
- Exclut : `pw_hash`, tokens de session, seeds/tokens d’examen, secrets serveurs.
- Inclut : identité minimale + liste des tentatives + grades + *seal receipts* (par défaut).
- `attempt_events` : optionnel et **minimisé** (sans payload).

### Pseudonymisation (droit à la minimisation)
```
qcm_server admin rgpd pseudonymize-user --user-id 123
```
- Refus si `allow_pseudonymization=false`.
- Met l’utilisateur en **disabled** (`disabled=1` et `is_disabled=1`), renseigne `anonymized_at_ms`, génère `pseudonym`, remplace `username` par un identifiant non direct (`anon_u{user_id}_{suffix}`).
- Conserve l’historique académique (`attempts`, `grades`, `receipts`) mais retire l’identifiant direct.

### Suppression totale (HARD DELETE) — ultra encadré
```
qcm_server admin rgpd delete-user --user-id 123
```
- Refus si `hard_delete_enabled=false` (default).
- Refus si `role != student`.
- Refus si l’utilisateur est référencé par des entités administratives (publisher/cohorts/regrade_runs…).
- Si autorisé : supprime les données training serveur + tentatives (cascade) + sessions, puis supprime `users`.

### Purge rétention
```
qcm_server admin rgpd purge-retention --dry-run
qcm_server admin rgpd purge-retention
```
- Calcule `cutoff_ms = now - retention_attempts_days`.
- Si `purge_only_sealed_attempts=true`, supprime uniquement les tentatives scellées.
- **v1 : ne purge pas `audit_log`** (chaîne append-only). `deleted_audit_rows = 0` et doc explicite.

## Gouvernance / opérabilité

- Commandes **CLI ops only** (machine d’admin), journaux d’audit obligatoires.
- Les exports RGPD sont des documents sensibles : stockage chiffré et contrôle d’accès (procédure ops).

## Limites (v1)

- **Pas de sync multi-device** : TRAINING local-first (IndexedDB) est géré par le navigateur.  
  Pour “effacement côté client”, l’utilisateur doit supprimer les données de site (Storage) ou utiliser un bouton UI (si implémenté dans une étape dédiée).
- `audit_log` est chaîné cryptographiquement : une purge nécessite une stratégie de **rotation/archivage** (hors Step20).
