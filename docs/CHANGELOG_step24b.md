# CHANGELOG — Step24b (Client perf: jitter heartbeat + backoff)

## Résumé

- **Anti-thundering herd côté client (EXAM)** :
  - ajout d’un **jitter initial** au démarrage de la boucle heartbeat (délai aléatoire `0..min(500ms, hb_interval)`),
  - remplacement de `setInterval` par une boucle **`setTimeout`** pour appliquer un **micro‑jitter** à chaque tick,
  - ajout d’un **backoff léger** en cas d’échec heartbeat (cap 5s) afin de réduire la pression serveur lors de pannes/transitoires.

- **Sécurité / invariants** (inchangés) :
  - HMAC/`seq` inchangés,
  - logique **offline / lockdown / purge** conservée (le verrouillage reste déclenché par les seuils liveness),
  - multi‑tab fallback inchangé,
  - EXAM/TRAINING/Admin/Grader : inchangés.

## Détails d’implémentation

- Source de vérité : `state.client_runtime.heartbeat_interval_ms` (fallback `1000`).
- Jitter initial : `rand(0..min(500, hb_interval_ms))`.
- Micro‑jitter : `jitter = min(200, hb_interval_ms*0.1)` puis `next = hb_interval_ms + rand(-jitter..+jitter)`.
- Backoff sur erreurs consécutives : `min(5000, 250 * 2^k)` (250ms, 500ms, 1s, 2s, 4s, 5s cap). Reset à succès.

## Fichiers ajoutés / modifiés

- `public/static/app.js` (modifié)
- `docs/CHANGELOG_step24b.md` (nouveau)
