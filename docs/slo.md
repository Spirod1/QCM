# SLO & budgets (Step28 — validation CDC)

**Source de vérité produit :** `CDC.md` (notamment §18, §23, §22, §24).  
Objectif : rendre **exécutables** les exigences “zéro lag” et la validation par charge (burst/steady/soak + fin d’examen).

> Rappel CDC : les SLO doivent être **chiffrés** (p95/p99 par endpoint clé) + un **taux d’erreurs max (5xx)**, et la validation doit fournir des **scripts reproductibles** et un critère **PASS/FAIL** strict.

## Machine cible & hypothèses (profil “mini-PC / Raspberry”)

**Cible A (mini-PC)**  
- CPU : x86_64 4 cœurs (ex. i3/i5 basse conso), 2.0+ GHz  
- RAM : 8 Go  
- Stockage : SSD (NVMe/SATA), ext4  
- OS : Linux (systemd)  
- TLS : reverse-proxy possible (nginx) ; sinon rustls direct (dev/staging)

**Cible B (Raspberry Pi)**  
- Modèle : Raspberry Pi 4 (4 à 8 Go)  
- Stockage : SSD USB 3 (fortement recommandé)  
- OS : Linux 64-bit

**Hypothèses de test** (à figer dans le rapport de charge)  
- Build : `cargo build --release` (LTO/strip/panic abort selon le repo).  
- Base SQLite locale en WAL (voir `config/config.toml` : `[db].journal_mode = "WAL"`).  
- Concurrence : **1000 connexions simultanées** (CDC) ; comptes élèves uniques (1 session / compte).  
- Config EXAM par défaut (CDC) : `heartbeat_interval_ms=3000`, `window_size=6`, request body max `65536` (64 KiB).

## SLO latence (ms) — endpoints clés EXAM

SLO exprimés en **p95** et **p99**. Les seuils “contractuels” existants sont dans `config/config.toml` → `[cdc.slo]`.

| Endpoint | SLO p95 (ms) | SLO p99 (ms) | Notes |
|---|---:|---:|---|
| `POST /exam/:id/ready` | 120 | 220 | Délivre `writer_token` + secrets ; doit rester “perceptuellement instantané”. |
| `POST /exam/:id/unlock_window` | 80 | 220 | Déverrouillage fenêtre N (défaut 6). |
| `POST /exam/:id/autosave` | 100 | 220 | **ACK sans perte** (CDC durabilité / idempotency). Valeur issue de `[cdc.slo].target_p95_ms_exam_autosave`. |
| `POST /exam/:id/heartbeat` | 30 | 220 | Liveness ; valeur issue de `[cdc.slo].target_p95_ms_exam_heartbeat`. |
| `POST /exam/:id/seal` | 150 | 220 | Scellage signé ; valeur issue de `[cdc.slo].target_p95_ms_exam_seal`. |

**Taux d’erreurs maximal (bloquant)**  
- `5xx rate <= 0.001` (0,1%) sur la fenêtre d’examen (valeur issue de `[cdc.slo].max_5xx_rate`).  
- `409/423` (conflit/lockdown) **attendus** dans les tests adversariaux (pas dans les tests nominal charge).

## Budgets payload / CPU / RAM

### Budgets payload (contrats)
- **Limite requêtes HTTP (toutes routes)** : `<= 64 KiB` (`[server].request_body_max_bytes=65536`).  
  ⇒ Les scénarios de charge **doivent** maintenir `autosave` sous cette limite.
- **Pack chiffré (EXAM)** : budget doc `<= 16 MiB` (`[cdc.runtime].max_pack_bytes=16777216`).  
  (Taille cible recommandée en prod : 1–4 MiB ; au-delà, le préchargement réseau devient le facteur dominant.)
- **Unlock window (réponse)** : cible `<= 96 KiB` (fenêtre N=6) ; au-delà, réduire médias / tailles d’items.
- **Autosave (requête)** : cible `<= 24 KiB` par tick (delta compressible, batching léger) ; hard cap 64 KiB.

### Budgets CPU/RAM (profil cible)
- CPU : p95 latence tenue sans saturation durable. **PASS** si charge steady 1000 VU avec CPU < 85% (moyenne 1 min) et sans montée p99 “catastrophique”.  
- RAM : **PASS** si RSS stable (pas de fuite) et **< 70%** RAM machine sur test soak (ex. 30–60 min).

## Critères PASS/FAIL (bloquants)

**PASS** si, sur la machine cible déclarée + dataset déclaré :  
1) Tous les SLO p95/p99 ci-dessus sont respectés (k6 thresholds).  
2) `5xx rate <= 0.001`.  
3) Pas d’augmentation monotone de la RAM (leak) sur soak.  
4) Aucun redémarrage serveur pendant un examen (CDC) ; les tests de charge ne doivent pas dépendre d’un restart.

**FAIL** sinon (un seul seuil dépassé suffit).
