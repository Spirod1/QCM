# Seuils d’alerting (première version) — EXAM prioritaire

Ce document définit des **seuils chiffrés** (v1) basés sur les métriques existantes, et les **actions** associées.
Ces seuils sont **à ajuster après mesures réelles** (load tests et examens pilotes).

> Objectif CDC : stabilité opérationnelle (mini‑PC / Raspberry), continuité EXAM, et dégradation contrôlée du non‑critique.

---

## Conventions

- **WARN** : action opérateur recommandée, continuité EXAM attendue.
- **CRIT** : risque d’impact EXAM ; activer procédures incident.
- Toutes les métriques sont exposées sur `/metrics` (format Prometheus texte).

Exemples PromQL sont indicatifs (si Prometheus/Alertmanager est utilisé).

---

## 1) Overload / mode dégradé

### Alerte : Mode dégradé activé
- **Métrique** : `qcm_overload_degraded_state` (gauge 0/1)
- **WARN** : `== 1` pendant `> 10s`
- **CRIT** : `== 1` pendant `> 120s` (dégradation durable)

**Symptôme**
- Rejet du non‑critique actif (admission control).

**Impact EXAM**
- Normalement faible (EXAM prioritaire). Peut indiquer saturation machine.

**Actions immédiates**
1) Vérifier CPU/RAM/I/O (top, iostat, free).
2) Stopper opérations admin lourdes.
3) Si reverse‑proxy : renforcer rate‑limit non‑critique (si déjà en place).
4) Surveiller latences p95/p99 routes EXAM (voir plus bas).

**Post‑mortem**
- Corréler avec `qcm_overload_rejected_noncritical_total` et latences.

Ex PromQL :
- `qcm_overload_degraded_state == 1`

### Alerte : Rejets non‑critiques (taux)
- **Métrique** : `qcm_overload_rejected_noncritical_total` (counter)
- **WARN** : `rate(...) > 5/s` sur `30s`
- **CRIT** : `rate(...) > 25/s` sur `60s`

**Symptôme**
- Non‑critique rejeté (503 + Retry-After) ; pression élevée.

**Impact EXAM**
- Doit protéger EXAM ; si l’impact se propage, regarder 5xx / latences.

Ex PromQL :
- `rate(qcm_overload_rejected_noncritical_total[30s]) > 5`

---

## 2) Autosave group‑commit (stabilité & durabilité)

### Alerte : Autosave queue depth élevé (backlog)
- **Métrique** : `qcm_autosave_gc_queue_depth` (gauge)
- Paramètre serveur (référence) : `[overload].autosave_gc_queue_depth_degraded` (défaut 500)
- **WARN** : `> 300` pendant `30s`
- **CRIT** : `>= 500` pendant `10s` (coïncide généralement avec entrée en mode dégradé “autosave_backlog”)

**Impact EXAM**
- Risque d’augmentation de latence autosave / unlock si I/O saturé.

**Actions immédiates**
1) Vérifier I/O disque (latence, saturation).
2) Couper non‑critique (exports/analytics).
3) Vérifier taille des payloads (limites Step31) et taux d’autosave côté clients.

Ex PromQL :
- `max_over_time(qcm_autosave_gc_queue_depth[30s]) > 300`

### Alerte : Autosave queue full (rejets)
- **Métrique** : `qcm_autosave_gc_rejected_full_total` (counter)
- **WARN** : `increase(...) >= 1` sur `5m`
- **CRIT** : `increase(...) >= 10` sur `5m`

**Impact EXAM**
- Une hausse signale que le serveur protège sa mémoire. Le client doit rester idempotent ; l’opérateur doit réduire la pression.

**Actions immédiates**
1) Même actions que backlog.
2) Si le non‑critique est à l’origine, appliquer rate‑limit.
3) Si durable, planifier un post‑mortem I/O (SSD vs SD, WAL, fsync).

Ex PromQL :
- `increase(qcm_autosave_gc_rejected_full_total[5m]) >= 1`

---

## 3) 5xx rate (SLO / stabilité)

La doc SLO impose un taux 5xx max (bloquant) : voir `docs/slo.md` (0,1% sur fenêtre examen).

### Alerte : 5xx rate au‑dessus budget
- **Métrique** : `qcm_http_requests_total{status_class="5xx"}`
- **WARN** : `5xx_rate > 0.2%` sur `1m`
- **CRIT** : `5xx_rate > 1%` sur `1m`

**Actions immédiates**
1) Vérifier `/readyz` (DB accessible).
2) Vérifier saturation CPU/RAM/I/O.
3) Lire logs d’erreurs (request_id) et isoler route (labels route/method).

Ex PromQL (indicatif) :
- `sum(rate(qcm_http_requests_total{status_class="5xx"}[1m])) / sum(rate(qcm_http_requests_total[1m])) > 0.002`

---

## 4) Latences p95/p99 (routes EXAM critiques)

Routes critiques (référence SLO) :
- `POST /exam/:id/ready`
- `POST /exam/:id/unlock_window`
- `POST /exam/:id/autosave`
- `POST /exam/:id/heartbeat`
- `POST /exam/:id/seal`

Seuils initiaux : alignés sur `docs/slo.md` (p95/p99).

### Alerte : p95 unlock_window dépasse SLO
- **WARN** : p95 > 80ms sur 2–5 minutes
- **CRIT** : p95 > 200ms sur 1 minute

Ex PromQL (histogram_quantile) :
- `histogram_quantile(0.95, sum(rate(qcm_http_request_duration_seconds_bucket{route="/exam/unlock_window"}[2m])) by (le)) > 0.08`

> Ajuster les fenêtres après observation réelle (échantillonnage, burst).

---

## Notes d’ajustement (après mesures)
Après 1–2 runs de charge et 1 examen pilote :
- recalibrer WARN/CRIT (éviter bruit),
- vérifier corrélation avec incidents réels,
- maintenir des seuils simples (anti‑complexité).
