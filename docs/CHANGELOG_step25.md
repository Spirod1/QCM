# CHANGELOG — Step25 (Déploiement Raspberry 2000)

## Ajouts
- `docs/raspberry-deploy.md` : guide complet “CDC-grade” (SSD, users, systemd, sysctl, backup/restore, freeze examen).
- `docs/proxy-tls.md` : guide reverse-proxy TLS (timeouts/keep-alive/body/header).
- `artifacts/systemd/qcm-server.service` : unit systemd prête à l’emploi (LimitNOFILE=65535 + hardening).
- `artifacts/sysctl/99-qcm.conf` : baseline sysctl (somaxconn/backlog/keepalive/FD).
- `artifacts/caddy/Caddyfile` : template Caddy TLS reverse-proxy (timeouts + body limit + headers).
- `config/raspberry.toml` : profil config complet (exemple) orienté Raspberry/2000 connexions.
  - `cdc.durability.heartbeat_durable_mode="batch"`
  - `cdc.durability.heartbeat_flush_interval_ms=10000`
  - `cdc.runtime.heartbeat_interval_ms=5000` (exemple, documenté)

## Non-changements (garantis)
- Aucune modification de la logique applicative Rust/JS.
- Aucun changement de la config par défaut `config/config.toml` (profil Raspberry ajouté séparément).
- EXAM/TRAINING/Admin/Grader inchangés (templates + docs uniquement).
