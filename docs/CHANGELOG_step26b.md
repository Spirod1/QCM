# Step26b — Compile blockers fix (autosave group commit)

## Fixes
- Fix: remove stray `pub` tokens in `src/exam.rs` (function declarations now `pub async fn ...`).
- Fix: add `AppState.autosave_tx` + `use tokio::sync::mpsc;` in `src/state.rs`.
- Fix: derive `Clone` for `HeartbeatRamEntry` (required by RAM snapshot/flush paths).
- Fix: `last_flush_ms` type consistency in `src/autosave_queue.rs` (no `Option`, keep `i64`).

## Files modified
- `src/exam.rs`
- `src/state.rs`
- `src/autosave_queue.rs`
- `docs/CHANGELOG_step26b.md`
