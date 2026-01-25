# SLO & budgets (Step16)

Cette étape formalise des **SLO contractuels** et des **budgets** (payload / limites),
sans ajouter d’instrumentation lourde ni d’alerting.

Les valeurs sont configurées dans `config/config.toml` via `[cdc.slo]` et `[cdc.runtime]`.

## SLO (cibles)

| Route (EXAM) | p95 cible | p99 cible (global) | Commentaire |
|---|---:|---:|---|
| `POST /exam/:id/heartbeat` | `cdc.slo.target_p95_ms_exam_heartbeat` | `cdc.slo.target_p99_ms_exam_any` | Doit rester très bas (liveness). |
| `POST /exam/:id/autosave` | `cdc.slo.target_p95_ms_exam_autosave` | `cdc.slo.target_p99_ms_exam_any` | Doit être stable sous charge. |
| `POST /exam/:id/seal` | `cdc.slo.target_p95_ms_exam_seal` | `cdc.slo.target_p99_ms_exam_any` | Scellage durable, plus coûteux. |

Taux d’erreur:
- `cdc.slo.max_5xx_rate` = budget maximum de 5xx sur la fenêtre d’examen.

> Les SLO sont **des contrats**: la mesure réelle doit être effectuée sur la cible matérielle (ex: Raspberry) lors de l’étape perf.

## Budgets payload / limites

- **Limite globale requêtes serveur** (appliquée): `server.request_body_max_bytes`
- **Valeur transmise au client** (informative): `cdc.runtime.max_request_body_bytes`  
  Recommandation: garder synchronisé avec `server.request_body_max_bytes`.

- **Budget pack chiffré** (contrat doc): `cdc.runtime.max_pack_bytes`  
  Note: non imposé côté serveur en Step16 (simple « budget » pour cadrer le sizing).

## Notes

- Step16 ne change pas la stack ni la logique critique; il met en place des paramètres pour rendre les optimisations futures « réglables ».

