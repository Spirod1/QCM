# CHANGELOG — Step16 (CDC Spec Lock + Config Sync)

Livrable: `QCM_Platform_native_step16_CDC_SpecLock_ConfigSync.zip`

## Ajouts / modifications

### Config serveur

- `config/config.toml`
  - Ajout section `[cdc]`, `[cdc.durability]`, `[cdc.runtime]`, `[cdc.slo]`.

- `src/config.rs`
  - Ajout parsing/structs `CdcConfig`, `CdcDurabilityConfig`, `CdcRuntimeConfig`, `CdcSloConfig`.
  - Ajout champ `cdc` dans `Config` avec defaults (compat si la section est absente).

### Exposition serveur → client

- `src/models.rs`
  - Ajout struct `ClientRuntimeConfig`.
  - Extension de `ReadyResponse` avec champ optionnel `client_runtime`.

- `src/exam.rs`
  - Construction du `client_runtime` depuis la config (`state.cfg.cdc.*`) et injection dans la réponse `/ready`.
  - Aucun champ existant supprimé.

### Client JS

- `public/static/app.js`
  - Ajout `state.client_runtime` avec fallbacks.
  - Lecture de `ready.client_runtime` (si présent) via `applyClientRuntimeFromReady`.
  - `HB_INTERVAL_MS` n’est plus hardcodé: valeur pilotée serveur avec fallback.
  - `HB_TIMEOUT_MS` (timeout fetch) peut aussi être piloté via `offline_grace_ms` (fallback conservé).

### Docs

- `docs/cdc-spec-lock.md`
- `docs/browser-compat.md`
- `docs/slo-budgets.md`
- `docs/CHANGELOG_step16.md`

## Non-changements garantis

- Pas de refactor massif.
- Pas de suppression de `native/`, ni modification des features `native_c`/`native_asm`.
- Pas de changement de sémantique EXAM/TRAINING/Admin/Grader par défaut.
- Aucune bonne réponse exposée côté client (EXAM).

