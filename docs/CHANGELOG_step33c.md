# CHANGELOG — Step33c

## Fix build (Windows)

- Fix build: export `crypto` module in `src/lib.rs` so `crate::crypto` resolves for `randomize` (removes `error[E0433]: could not find crypto in the crate root`).

## Files changed

- `src/lib.rs` (add `pub mod crypto;`)
- `docs/CHANGELOG_step33c.md` (this file)
