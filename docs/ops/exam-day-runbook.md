# Runbook — Jour J Examen (freeze, checks, monitoring, rollback)

Ce document est le **guide opérateur** “jour J” pour un examen en production, conforme au CDC :
- **Priorité EXAM** (ready/unlock/heartbeat/autosave/seal) ; 
- **Pas de redémarrage pendant examen** (sauf plan d’urgence explicitement documenté) ;
- **Mode dégradé contrôlé** : le serveur protège EXAM en rejetant le non‑critique.

---

## J‑7 : préparation (preuve & validation)

### 1) Validation charge (preuves)
- Exécuter les scripts de charge (burst/steady/soak/fin d’exam) et remplir le rapport :
  - `docs/proofs/load-test-report-template.md`
- Critères PASS/FAIL : voir `docs/slo.md`.

### 2) Restauration (preuve)
- Effectuer un restore drill complet (machine identique ou proche) et remplir :
  - `docs/proofs/restore-drill-report-template.md`
- Références procédures : `docs/ops/backup-policy.md`, `docs/ops/restore-drills.md`.

### 3) Validation sécurité (preuve)
- Appliquer les checklists et remplir :
  - `docs/proofs/security-validation-report-template.md`
- Références : `docs/security-validation-plan.md`, `tools/security/checklists/*`.

---

## J‑1 : freeze & checks machine

### 1) Freeze “anti-changement”
Objectif : **geler** tout ce qui peut déstabiliser l’examen.

- Activer le freeze applicatif (si supporté par le binaire) :
```bash
./target/release/qcm_server --config config/config.toml admin freeze on
```

- Vérifier le statut (ou l’équivalent) :
```bash
./target/release/qcm_server --config config/config.toml admin freeze status
```

> Pendant le freeze : aucune opération admin “lourde” (exports, regrade, analytics) pendant les heures d’examen.

### 2) Checks système (minimum)
- **Disque** : espace libre suffisant (recommandation initiale : >= 20% libre, et >= 2× la taille DB/WAL attendue).
- **RAM** : swap désactivé si possible (éviter latences IO), ou swap strictement limité.
- **ulimit / fichiers** (ex. 10k) :
```bash
ulimit -n
```
- **Horloge** : NTP actif / dérive faible (temps officiel côté serveur).
- **TLS** : certs valides, chaîne OK (si reverse-proxy).
- **Process manager** : systemd recommandé (redémarrage auto *hors examen* uniquement).

### 3) Checks applicatifs (avant ouverture)
- Santé :
```bash
curl -fsS http://127.0.0.1:3000/healthz
curl -fsS http://127.0.0.1:3000/readyz
```
- Vérifier `/metrics` :
```bash
curl -fsS http://127.0.0.1:3000/metrics | head
```

---

## J‑0 : exécution examen (monitoring & discipline)

## Règle d’or (CDC)
- **Interdit** : déploiement, migration, changement de config nécessitant restart, reboot machine.
- **Toléré** : opérations de supervision (lecture métriques), limitation de trafic non‑critique via reverse‑proxy (si déjà prêt).

### Monitoring live : quoi regarder (au minimum)
1) **Mode dégradé**  
- `qcm_overload_degraded_state` (0/1)
- `qcm_overload_rejected_noncritical_total` (compteur)

2) **Autosave group‑commit**  
- `qcm_autosave_gc_queue_depth` (gauge)
- `qcm_autosave_gc_rejected_full_total` (compteur)

3) **Santé HTTP**  
- `qcm_http_requests_total{status_class="5xx"}` (taux)
- `qcm_http_request_duration_seconds` (p95/p99 par route critique)

Seuils et actions : voir `docs/ops/alerting-thresholds.md`.

---

## Procédure incident “pendant examen” (priorité EXAM)

### A) Overload / serveur occupé
**Symptômes**
- `qcm_overload_degraded_state=1`
- Rejets non‑critiques en hausse

**Impact EXAM**
- Le non‑critique est rejeté volontairement ; EXAM doit rester fluide.

**Actions immédiates**
1) Stopper toute action admin non essentielle (exports, regrade).
2) Si reverse‑proxy : appliquer un rate limit sur routes non‑critiques (si déjà configuré).
3) Vérifier que les routes EXAM continuent de répondre (ready/unlock/heartbeat/autosave/seal).

### B) Autosave backlog (queue depth élevé)
**Symptômes**
- `qcm_autosave_gc_queue_depth` augmente durablement
- `qcm_autosave_gc_rejected_full_total` augmente

**Actions immédiates**
1) Surveiller la latence / I/O disque.
2) Réduire la pression : limiter non‑critique (proxy) + vérifier absence de batch admin.
3) **Ne pas redémarrer** pendant l’examen (risque de pertes perçues / indisponibilité).

### C) Hausse 5xx / timeouts
**Actions immédiates**
1) Confirmer que la DB est accessible (`/readyz`).
2) Vérifier saturation CPU/RAM/I/O (outils OS).
3) Prioriser la continuité : l’objectif est de maintenir autosave/heartbeat/unlock/seal.

---

## Rollback & redémarrage (hors examen)

### Principe
- Le rollback est **hors fenêtre examen** (CDC).
- La procédure “freeze/rollback” est détaillée dans :
  - `docs/ops/exam-freeze-and-rollback.md`

### Cas d’urgence extrême (exception)
Uniquement si indisponibilité totale et risques supérieurs à l’interdiction de restart :
- Décision validée par responsable examen.
- Documenter l’incident et conserver les preuves (logs + métriques + request_id).
- Remplir post‑mortem (voir `docs/ops/incident-response.md`).
