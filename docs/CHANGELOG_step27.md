# Changelog — Step27 — Autosave retry request-id stable + backoff (client)

## Changements

- **Client EXAM autosave** : `x-request-id` stable pendant les retries (idempotency réelle).
- **Retry/backoff** : retries sur erreurs transitoires (503/502/504/timeout) avec backoff exponentiel + jitter (cap 10s).
- **UX minimale** : statut discret « Serveur occupé, nouvelle tentative… » puis « Sauvegardé ».

## Fichiers modifiés

- `public/static/app.js`
- `docs/perf-autosave-group-commit.md`

## Fichiers ajoutés

- `docs/autosave-retry-idempotency.md`
- `docs/CHANGELOG_step27.md`
