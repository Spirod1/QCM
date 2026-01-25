# CHANGELOG — Step29b (Compile-fix OverloadConfig defaults)

## Résumé

- Fix: add missing `default_overload_*` functions used by `OverloadConfig` serde defaults (compile blocker).
- Aucune modification de logique du mode dégradé / middleware (Step29 inchangé).

## Fichiers modifiés

- `src/config.rs`
  - Ajout des fonctions :
    - `default_overload_enabled()`
    - `default_overload_max_inflight_total()`
    - `default_overload_max_inflight_non_critical()`
    - `default_overload_retry_after_seconds()`
    - `default_overload_hysteresis_ms()`
    - `default_overload_autosave_gc_queue_depth_degraded()`

## Fichiers ajoutés

- `docs/CHANGELOG_step29b.md`
