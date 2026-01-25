# CHANGELOG — Step24f (Syntax fix)

## Fix
- Fix: rendre `installExamMonitors` **async** et attendre son exécution dans les flows EXAM (utilise `await` pour purge fail-closed et capteurs anti-triche).

## Fichiers modifiés
- `public/static/app.js`

## Notes
- Aucun changement de logique **perf** (jitter/backoff heartbeat) ni de logique **sécurité EXAM** (purge offline/lockdown, HMAC/seq, multi-tab fallback).
