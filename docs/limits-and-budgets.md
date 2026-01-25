# Limits and budgets (server)

Objectif : protéger la stabilité **single machine / Raspberry** contre des requêtes démesurées (RAM/IO/latences), tout en restant compatible avec le protocole existant (EXAM prioritaire).

## Limites applicatives (config)

Ces limites sont configurables via `[limits]` dans `config/config.toml` (et `config/raspberry.toml`).

### `limits.max_request_body_bytes` (HTTP body global)

- **Défaut** : `1_048_576` (1 MiB)
- **Application** : limite hard via `axum::extract::DefaultBodyLimit::max(...)`
- **Comportement** : au-delà → **413 Payload Too Large**

But : éviter qu’un payload géant (volontaire ou accidentel) consume la RAM/IO et dégrade les endpoints EXAM critiques.

**PASS/FAIL** : une requête POST > `max_request_body_bytes` doit retourner 413.

### `limits.max_manifest_bytes` (pack manifest)

- **Défaut** : `250_000` bytes (~250 KiB)
- **Contexte** : sérialisation du manifest pack côté serveur
- **Comportement** : au-delà → **413** avec code erreur `manifest_too_large`

But : empêcher la génération d’un manifest disproportionné (structure/metadata trop volumineuse) qui nuirait à la stabilité.

**PASS/FAIL** : si `manifest_bytes.len() > max_manifest_bytes` → 413 (`manifest_too_large`), jamais 500.

### `limits.max_autosave_items` (autosave delta answers)

- **Défaut** : `200` items (`answers[]`)
- **Contexte** : `POST /exam/:exam_version_id/autosave`
- **Comportement** : au-delà → **413** avec code erreur `autosave_too_large`

But : borner le coût CPU/DB d’un autosave “delta” trop gros, surtout sous surcharge.

**PASS/FAIL** : si `answers.len() > max_autosave_items` → 413 (`autosave_too_large`).

## Ajuster en prod (guidelines)

- Raspberry/mini-PC : garder `max_request_body_bytes` **≤ 1–2 MiB** sauf besoin réel (et mesures).
- Si vous observez des 413 légitimes :
  1) identifier la route (logs + `request_id`)
  2) vérifier si le client envoie des payloads anormalement gros (bug / boucle / duplication)
  3) n’augmenter la limite que si nécessaire, par petits incréments.

## Notes EXAM (CDC)

- Les limites ne changent pas le protocole EXAM (HMAC/seq/idempotency/offline purge/seal).
- Sous surcharge, le mode dégradé (Step29) doit continuer à prioriser `unlock_window`, `heartbeat`, `autosave`, `seal`.
