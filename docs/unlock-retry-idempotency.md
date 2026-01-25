# Retry `unlock_window` avec `x-request-id` stable (EXAM)

Objectif : rendre `unlock_window` robuste aux erreurs transitoires (mode dégradé / surcharge) **sans casser** les invariants EXAM (anti-rejeu, fenêtre N, purge offline, seal).

## Invariants respectés (CDC)

- **Aucune bonne réponse côté client** : `unlock_window` ne délivre que le matériel de clé pour déchiffrer **la fenêtre N** autorisée.
- **Fenêtre N strictement bornée** : le client ne déchiffre que `[from..to]` et purge immédiatement tout index hors fenêtre.
- **Offline purge** : en cas de vrai offline (`navigator.onLine === false`), l’UI déclenche le lockdown/purge existant.
- **Idempotency** : tant que l’on retry *le même unlock* (même `want_idx` pour la même `attempt_id`), le client réutilise **le même `x-request-id`**.

## Règles de retry (client)

Implémenté dans `public/static/app.js` (fonction `ensureIdxUnlocked`).

### Quand retry ?

Retry **uniquement** sur erreurs transitoires :
- HTTP `503` (overload / admission control)
- HTTP `502` / `504` (gateway/transient)
- HTTP `429` (limitation temporaire)
- erreurs réseau (`TypeError`) ou timeout (`AbortError`) *tant que `navigator.onLine` est vrai*

### Quand NE PAS retry ?

- Toute erreur fatale / protocolaire : `401`, `403`, `409`, `423` (lockdown)…
- Tout signal lockdown (`error.code = locked_down`) déclenche la logique existante et stoppe le retry.

### Bornes

- **Max essais** : 8
- **Temps max total** : 30s
- Backoff exponentiel borné : `min(5000ms, 250ms * 2^k) ±20% jitter`

### UX

- Message discret pendant retry : « Serveur occupé, nouvelle tentative… »
- Après épuisement : « Impossible de débloquer (serveur surchargé). Prévenez le surveillant. »

## Notes serveur

Aucun changement de protocole serveur requis.
La stabilité de `x-request-id` permet au serveur (présent ou futur) de traiter `unlock_window` de façon idempotente si un mécanisme de déduplication est ajouté.
