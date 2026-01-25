# EXAM — Autosave retry & idempotency (request-id stable)

## Problème : backpressure + retries = écritures multipliées

Avec le **group-commit autosave**, le serveur peut appliquer du **backpressure** quand la queue est pleine (réponse **503** / `server_busy`).
Si le client *retente* avec un **nouveau** `x-request-id` à chaque tentative, on perd le bénéfice de l’**idempotency** et on risque :

- des écritures DB supplémentaires (idempotency rows + mutations),
- une amplification de charge précisément pendant une saturation,
- un p95/p99 instable.

## Règle CDC côté client : request-id stable tant que l’autosave n’est pas ACK

Pour chaque autosave envoyé au serveur :

- générer un `x-request-id` **une seule fois**,
- **réutiliser** le même `x-request-id` pour tous les retries jusqu’au succès,
- garder le couple **(seq, payload)** **immuable** jusqu’au succès (anti‑rejeu + idempotency cohérente).

## Stratégie d’implémentation

### 1 inflight à la fois + coalescing “latest pending”

- **1 autosave inflight** maximum.
- Si l’utilisateur continue à répondre pendant qu’un autosave est en retry :
  - on ne change pas l’inflight,
  - on **coalesce** les nouvelles réponses dans une map `autosave_pending`,
  - une fois l’inflight ACK, on envoie un nouvel autosave avec la dernière version pending.

### Retry/backoff (transient uniquement)

Retry uniquement sur erreurs transitoires :
- HTTP **503** (serveur occupé),
- éventuellement **502/504** (proxy/transient),
- timeout réseau.

Backoff exponentiel (cap 10s) + jitter :
- `backoff = min(10_000, 250 * 2^k)` avec jitter ±20%,
- stop après ~30s ou un nombre de tentatives borné.

### UX minimale

Pendant la saturation, afficher un statut non bloquant :
- « Serveur occupé, nouvelle tentative… »
puis revenir à :
- « Sauvegardé » après succès.

## Limites

- En cas de **perte réelle de liveness** (offline), la logique CDC *fail‑closed* reste prioritaire (purge + écran bloquant).
- Le batching serveur limite la taille d’un lot (ex: 10 deltas) : le client envoie en lots successifs si nécessaire.

## Pending non destructif (no-loss) + coalescing “latest pending”

Le client maintient un **`autosave_pending` non destructif** :

- `takePendingAutosaveBatch()` ne fait qu'un **snapshot** des entrées à envoyer (aucune suppression).
- Les entrées sont supprimées de `autosave_pending` **uniquement après un ACK serveur**,
  et **uniquement** si la valeur pending n'a pas changé depuis l'envoi (comparaison JSON).

Conséquence : si un autosave est en retry et que l'utilisateur modifie une réponse,
la nouvelle valeur reste en pending et sera envoyée dans un autosave ultérieur.

