# CHANGELOG — Step26 (Autosave group-commit)

## Ajouts

- Config (désactivé par défaut) : group-commit des écritures **autosave** via une writer queue + batching fenêtre courte.
- Writer loop tokio + `spawn_blocking` pour I/O rusqlite.
- Backpressure : 503 `server_busy` quand la queue autosave est pleine.

## Fichiers modifiés / ajoutés

- `config/config.toml`
- `src/config.rs`
- `src/state.rs`
- `src/exam.rs`
- `src/http/idempotency.rs`
- `src/autosave_queue.rs` (nouveau)
- `docs/perf-autosave-group-commit.md` (nouveau)
- `docs/perf-2000-raspberry.md`
- `docs/CHANGELOG_step26.md`
