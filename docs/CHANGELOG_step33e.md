# CHANGELOG — Step33e (BuildFix Auth/Exam delimiters)

## Fix
- Fix build: close `parse_cookie` properly; fix seal idempotency tuple returns and delimiters.

## Fichiers modifiés
- `src/auth.rs` — fermeture de `parse_cookie` + suppression d’une accolade superflue après `role_requires_mfa`.
- `src/exam.rs` — correction des retours `Ok((200, SealResponse{..}))` dans le handler `seal` (idempotency).
- `docs/CHANGELOG_step33e.md`
