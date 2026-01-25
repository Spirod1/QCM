# Fuzzing (Step28) — harness optionnel

Objectif : préparer un fuzz harness ciblant le parsing “pack binaire” (EXPK) et valider l’équivalence
**native C/ASM** vs **fallback Rust** sur les cas valides/invalide.

⚠️ Ce dossier est **optionnel** : il ne fait pas partie du build normal.
Il nécessite généralement **nightly** + `cargo-fuzz`.

## Installer
- Rust nightly : `rustup toolchain install nightly`
- cargo-fuzz : `cargo install cargo-fuzz`

## Lancer (local)
Depuis la racine du repo :
```bash
cd tools/fuzz
cargo +nightly fuzz run expk_extract --manifest-path fuzz/Cargo.toml
```

## Notes
- Le fuzz cible `qcm_server::native::expk_extract_block` et compare au fallback `qcm_server::native::fallback::expk_extract_block`.
- Aucune donnée “bonne réponse” n’est impliquée : c’est du parsing de conteneur binaire.
- Pour augmenter la couverture, fournir des corpus seeds (packs réels anonymisés) dans `tools/fuzz/corpus/` (non inclus ici).
