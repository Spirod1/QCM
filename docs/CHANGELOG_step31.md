# CHANGELOG — Step31 (Limits / Budgets / BodyLimit)

## Fix / Feature
- Add strict HTTP request body limit (413) to protect RAM/IO under overload.
- Normalize product budgets for request body, pack manifest, and autosave items.
- Fix incorrect status code for oversized manifest (`manifest_too_large`: 500 → 413).
- Add autosave items bound (`autosave_too_large`: 413).

## Files modified / added
- Modified: `src/config.rs` — add `LimitsConfig` + default limits functions.
- Modified: `config/config.toml` — add `[limits]` section (coherent defaults).
- Modified: `config/raspberry.toml` — add `[limits]` section (coherent defaults).
- Modified: `src/main.rs` — apply `DefaultBodyLimit` using `cfg.limits.max_request_body_bytes`.
- Modified: `src/pack.rs` — enforce `max_manifest_bytes`, return 413 on oversize.
- Modified: `src/exam.rs` — enforce `max_autosave_items`, return 413 on oversize.
- Added: `docs/limits-and-budgets.md` — documentation (PASS/FAIL + tuning).
