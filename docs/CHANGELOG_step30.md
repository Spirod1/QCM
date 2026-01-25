# CHANGELOG — Step30

## Objectif
Retry `unlock_window` en EXAM avec **`x-request-id` stable** (idempotency réelle) et backoff borné, afin d’être robuste sous surcharge / mode dégradé, sans changer la sécurité EXAM.

## Modifications

- `public/static/app.js`
  - Ajout d’un état runtime `unlock_inflight` dans `state.exam`.
  - Ajout d’un retry borné (max essais + max temps) sur erreurs transitoires (`503/502/504/429`, timeout, erreurs réseau) avec **réutilisation du même `x-request-id`** tant que la payload reste identique.
  - Ajout d’un statut UI discret `examUnlockStatus` (sans spam) pour indiquer les retries/échec.
- `docs/unlock-retry-idempotency.md`
  - Documentation des règles d’idempotency, des bornes, et des conditions de retry.

## Non-changements (volontaires)
- Aucun changement du protocole EXAM (HMAC, anti-rejeu, seq/ack, purge offline, seal).
- Aucun changement serveur requis.
