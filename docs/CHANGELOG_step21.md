# CHANGELOG — Step21 — Ed25519 Key Rotation (keyring + kid verification)

## Résumé

- Ajout support config `security.ed25519_verify_keys[]` (keyring de vérification).
- Construction d’un keyring `kid -> VerifyingKey` dans `AppState` (clé active + historiques).
- Fix critique : vérification des receipts par **kid** (au lieu de la seule clé active).
- Ajout commandes ops :
  - `qcm_server admin keys show-public`
  - `qcm_server admin keys rotate-ed25519`
- Extension `/public/keys` : exposition optionnelle du keyring (clé publique uniquement).

## Fichiers modifiés

- `config/config.toml`
- `src/config.rs`
- `src/state.rs`
- `src/grader.rs`
- `src/models.rs`
- `src/exam.rs`
- `src/main.rs`

## Fichiers ajoutés

- `docs/key-rotation.md`
- `docs/CHANGELOG_step21.md`

## Notes compat

- Rétro-compat : si `ed25519_verify_keys` absent → vide par défaut.
- EXAM/TRAINING/Admin/Grader : comportement fonctionnel inchangé (hors vérification receipts anciens après rotation, désormais OK).
