# Déploiement Raspberry “CDC-grade” (≈2000 connexions) — SSD + RAM

## Objectif
Déployer la plateforme QCM sur **Raspberry Pi (ARM64)** avec **SSD obligatoire** (DB/audit/logs durables) et un tuning orienté **2000 connexions simultanées**, **sans modifier la logique applicative**.

> CDC (ops) : politique stricte **« pas de redémarrage pendant l’examen »**, déploiements gelés, maintenance hors fenêtre, supervision active, et plan d’urgence. (Réf : CDC.md — passages “pas de redémarrage pendant l’examen”.)

---

## Matériel / OS recommandés
- **Raspberry Pi 5** (ou Pi 4) en **ARM64** (Raspberry Pi OS 64-bit / Debian).
- **RAM** : 8 Go recommandé (4 Go minimum selon taille des cohortes et pression proxy).
- **SSD USB 3.0** obligatoire (éviter microSD pour WAL + audit + journald).
- Réseau : **Ethernet gigabit** (Wi‑Fi déconseillé).
- Optionnel mais fortement recommandé : **UPS** + arrêt propre.

---

## Layout des répertoires (proposé)
- `/opt/qcm/` : binaire + assets (read-only en prod)
- `/etc/qcm/config.toml` : configuration (secrets) (read-only)
- `/var/lib/qcm/` : **data_dir** + SQLite DB + WAL + audit + backups (sur SSD)
- `/var/log/qcm/` : logs applicatifs si exportés (sinon journald)

Le service systemd fourni crée automatiquement `/var/lib/qcm` et `/var/log/qcm` via `StateDirectory=/LogsDirectory=`.

---

## Montage SSD (ext4) + noatime
1. Partitionner et formater (exemple) :
```bash
sudo mkfs.ext4 /dev/sda1
sudo mkdir -p /mnt/qcm-ssd
```

2. Monter temporairement :
```bash
sudo mount /dev/sda1 /mnt/qcm-ssd
```

3. `fstab` (exemple, à adapter avec UUID) :
```fstab
UUID=<UUID> /mnt/qcm-ssd ext4 defaults,noatime,nodiratime 0 2
```

4. Déplacer l’état sur SSD (exemple) :
```bash
sudo mkdir -p /mnt/qcm-ssd/var-lib-qcm
sudo mkdir -p /mnt/qcm-ssd/var-log-qcm
sudo chown -R qcm:qcm /mnt/qcm-ssd/var-lib-qcm /mnt/qcm-ssd/var-log-qcm
```

5. Binder vers les chemins standards :
```bash
sudo mkdir -p /var/lib/qcm /var/log/qcm
sudo mount --bind /mnt/qcm-ssd/var-lib-qcm /var/lib/qcm
sudo mount --bind /mnt/qcm-ssd/var-log-qcm /var/log/qcm
```

(Option : rendre ces bind mounts persistants via `fstab`.)

---

## User dédié + permissions
Créer un utilisateur système non‑interactif :
```bash
sudo useradd --system --home /opt/qcm --shell /usr/sbin/nologin qcm || true
sudo install -d -o qcm -g qcm -m 0750 /opt/qcm /etc/qcm /var/lib/qcm /var/log/qcm
```

---

## Build & installation binaire
Le repo contient des scripts (non exécutés ici) :
- `scripts/build_release.sh`
- `scripts/release_pack.sh`

Sur Raspberry (build local) :
```bash
./scripts/build_release.sh
sudo install -D -m 0755 target/release/qcm_server /opt/qcm/bin/qcm_server
sudo rsync -a --delete public/ /opt/qcm/public/
sudo rsync -a --delete data/ /opt/qcm/data/   # si utile
```

---

## Configuration (profil Raspberry)
Un exemple complet est fourni : `config/raspberry.toml`.

Installer en prod (exemple) :
```bash
sudo install -D -m 0640 config/raspberry.toml /etc/qcm/config.toml
sudo chown root:qcm /etc/qcm/config.toml
```

Points clés du profil :
- `cdc.durability.heartbeat_durable_mode="batch"`
- `cdc.durability.heartbeat_flush_interval_ms=10000`
- `cdc.runtime.heartbeat_interval_ms=5000` (réduit la charge “tick”)
- `server.data_dir="/var/lib/qcm"` et `db.path="/var/lib/qcm/qcm.sqlite"`
- `server.base_url="https://qcm.example.org"` (doit matcher l’origin navigateur)

⚠️ Secrets : `root_secret_b64` et `ed25519_seed_b64` sont des placeholders valides mais **doivent être remplacés** en prod.

---

## systemd (service)
Unit fournie : `artifacts/systemd/qcm-server.service`.

Installer / activer :
```bash
sudo install -D -m 0644 artifacts/systemd/qcm-server.service /etc/systemd/system/qcm-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now qcm-server
```

Commandes utiles :
```bash
sudo systemctl status qcm-server
sudo systemctl restart qcm-server
sudo systemctl stop qcm-server
journalctl -u qcm-server -f
```

---

## sysctl + FD (2000 connexions)
- Le service fixe `LimitNOFILE=65535` (par process).
- Un baseline sysctl est fourni : `artifacts/sysctl/99-qcm.conf`.

Installer :
```bash
sudo install -D -m 0644 artifacts/sysctl/99-qcm.conf /etc/sysctl.d/99-qcm.conf
sudo sysctl --system
```

Important :
- Adapter les valeurs au kernel + proxy + charge réelle.
- La priorité est : **FD**, **somaxconn/backlog**, **time_wait/keepalive**.

---

## Reverse-proxy TLS
Template recommandé : **Caddy** (simple) dans `artifacts/caddy/Caddyfile`.

Voir `docs/proxy-tls.md` pour :
- timeouts/read/write/idle,
- keep-alive,
- limites body,
- headers sécurité.

---

## Backup / restore (CDC)
Le repo inclut un “restore drill” :
```bash
# crée un backup, vérifie sha256, restaure sur une DB séparée, démarre un serveur de validation
./scripts/restore_drill.sh /etc/qcm/config.toml 31999
```

Copie secondaire (CDC “double sauvegarde”) :
```bash
./scripts/backup_secondary_copy.sh <PRIMARY_BACKUP_PATH> <SECONDARY_DIR>
```

> CDC (ops) : **double sauvegarde** + drill régulier, et **freeze déploiement** pendant les sessions d’examen.

---

## Notes opérationnelles (CDC)
- Ne jamais redémarrer pendant examen (freeze process).
- Les changements infra (kernel/sysctl/proxy) doivent être planifiés et validés hors fenêtre.
- Superviser : connexions actives, latence p95/p99, erreurs, heartbeats manquants, I/O SSD.
