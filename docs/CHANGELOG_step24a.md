# CHANGELOG — Step24a (Perf config prep + docs Raspberry 2000)

## Résumé

- **Préparation perf (sans changement de runtime par défaut)** :
  - exposition/clarification des paramètres CDC liés au **tick heartbeat** (`[cdc.runtime]`) et à la **durabilité heartbeat** (`[cdc.durability]`).
- **Documentation** :
  - nouveau guide `docs/perf-2000-raspberry.md` : risques “thundering herd”, pourquoi jitter + batching, rappel des invariants CDC (ACK durable pour seal/submit).

**EXAM/TRAINING/Admin/Grader** : inchangés.  
**Valeurs par défaut** : inchangées (`heartbeat_interval_ms = 1000`, `heartbeat_durable_mode = "immediate"`).

## Fichiers ajoutés / modifiés

- `docs/perf-2000-raspberry.md` (nouveau)
- `docs/CHANGELOG_step24a.md` (ce fichier)

