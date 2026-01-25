# CHANGELOG — Step24d — Perf: Watchdog offline RAM-first (fallback DB)

## Objectif

Garantir que le watchdog serveur (anti-offline CDC) reste strict lorsque la DB n’est **pas** flushée à chaque heartbeat (modes `batch` / `none`) : **source de vérité = RAM**, avec fallback DB au reboot.

## Résumé

- Le watchdog lit désormais `last_seen_ms` depuis `AppState.heartbeat_ram` **en priorité**.
- Si aucune entrée RAM n’existe (ex. **reboot**), fallback sur `attempts.last_seen_ms` en base.
- La logique de bascule `ACTIVE` ↔ `LOCKDOWN` du watchdog reste inchangée (idempotente) — seule la **source** de `last_seen_ms` change.

## Fichiers modifiés

- `src/main.rs` — watchdog: lecture `last_seen_ms` RAM-first, fallback DB si entrée absente.
- `docs/perf-2000-raspberry.md` — ajout section “watchdog uses RAM”.

## Invariants

- Aucun changement des transitions EXAM / logique de lockdown (uniquement la source de `last_seen_ms`).
- Les invariants CDC restent inchangés : `seal/submit` ACK ⇒ durable, purge offline côté client, scoring serveur.
