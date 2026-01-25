# CHANGELOG — Step29 (Mode dégradé contrôlé + priorité EXAM)

Objectif : implémenter un **admission control** côté serveur (mode dégradé) afin de protéger la continuité **EXAM**
(ready/unlock/heartbeat/autosave/seal) sur machine contrainte (mini‑PC/Raspberry), en dégradant d’abord le non‑critique.

## Fichiers ajoutés

- `src/overload.rs`  
  OverloadController global (compteurs inflight, état degraded + raison + hysteresis) et classification stable des routes.
- `src/http/overload_mw.rs`  
  Middleware axum/tower : admission control, rejet non‑critique en 503 + Retry‑After + JSON stable.
- `docs/ops/overload-mode.md`  
  Documentation ops : routes critiques vs non‑critiques, politique, config, métriques, actions pendant un examen.

## Fichiers modifiés

- `src/main.rs`  
  Ajout du middleware overload dans la pile (sans changer le protocole client).
- `src/state.rs`  
  Ajout de `state.overload` (Arc<OverloadController>) initialisé depuis la config.
- `src/config.rs`  
  Ajout de `[overload]` (OverloadConfig) + defaults.
- `src/http/mod.rs`  
  Export du module `overload_mw`.
- `src/metrics.rs`  
  Ajout métriques : `qcm_overload_degraded_state`, `qcm_overload_rejected_noncritical_total`.
- `src/error.rs`  
  Ajout automatique du header `Retry-After` quand `error.retry_after_ms` est présent.
- `config/config.toml`  
  Ajout section `[overload]` (valeurs par défaut dev/mini‑PC).
- `config/raspberry.toml`  
  Ajout section `[overload]` (valeurs plus conservatrices Raspberry).
- `docs/runbook_ops.md`  
  Ajout d’une section opératoire “Mode dégradé (overload)”.

## Notes compat / invariants

- Aucun changement requis côté client (réponse 503 non‑critique uniquement).
- Les endpoints EXAM restent servis en best‑effort ; le non‑critique est rejeté en premier.
- Aucun contenu de correction / “bonnes réponses” n’est exposé côté étudiant.
