# CHANGELOG — Step25b (Raspberry profil: cohérence runtime)

## Fix
- `config/raspberry.toml` : `cdc.runtime.heartbeat_interval_ms` aligné sur **5000ms** (au lieu de 1000ms) pour réduire le RPS heartbeat à ~2000 clients et matcher `[exam].heartbeat_interval_ms`.
- `config/raspberry.toml` : `cdc.runtime.offline_grace_ms` aligné sur **10000ms** (cohérent avec `[exam].hb_timeout_ms` / `[exam].server_offline_lock_ms`).

## Fichiers modifiés
- `config/raspberry.toml`
- `docs/CHANGELOG_step25b.md`
