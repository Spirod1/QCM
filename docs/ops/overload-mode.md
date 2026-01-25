# Mode dégradé contrôlé (Overload / Admission control)

Objectif : préserver la continuité **EXAM** (READY/ACTIVE, heartbeat, unlock, autosave, seal) en cas de surcharge
(CPU/RAM/IO/latences, mini‑PC / Raspberry), en dégradant **en premier** le non‑critique.  
Référence CDC : objectifs de stabilité/charge sur mini‑PC (§1) et exigence de « dégradation contrôlée » (§28).

## 1) Classification stable des routes (critique vs non‑critique)

### Routes CRITIQUES (prioritaires, servies en best‑effort)
- EXAM :
  - `POST /exam/:id/preopen`
  - `POST /exam/:id/ready`
  - `GET  /exam/:id/status`
  - `POST /exam/:id/resume`
  - `POST /exam/:id/unlock_window`
  - `GET  /exam/:id/item`
  - `POST /exam/:id/heartbeat`
  - `POST /exam/:id/autosave`
  - `POST /exam/:id/event`
  - `POST /exam/:id/seal`
  - `GET  /packs/:attempt_id`
- Bootstrap / reconnect / reload :
  - `GET /` `GET /index.html` `GET /app.js` `GET /styles.css` `GET /static/*`
  - `POST /login` `POST /logout` `GET /me`
  - `GET /public/*` (exams, keys, resolve_access)
  - `GET /join/:token` `GET /code/:code`
- Ops minimal :
  - `GET /healthz` `GET /readyz` `GET /metrics`

### Routes NON‑CRITIQUES (dégradées en premier)
- Admin / correcteur :
  - `GET|POST /admin/*`
  - `GET|POST /grader/*`
  - `POST /mfa/*` (MFA sert surtout admin/correcteur ; non indispensable à la continuité EXAM côté étudiant)
- Entraînement :
  - `GET|POST /training/*`

> Par défaut, toute route non reconnue (hors assets statiques) est classée **non‑critique** afin de réduire la surface servie
pendant la surcharge.

## 2) Politique en mode dégradé

### Déclencheurs (simples, robustes)
- **Inflight total** (critique + non‑critique) dépasse `max_inflight_total` ⇒ entrée en mode dégradé.
- **Signal optionnel** : profondeur de file autosave group‑commit `autosave_gc_queue_depth_degraded` ⇒ entrée en mode dégradé.
- **Hysteresis** `hysteresis_ms` : évite le “flapping” (entrée/sortie en boucle).

### Décision d’admission
- Si **degraded = true** :
  - **non‑critique** ⇒ rejet immédiat `503` + `Retry-After` + JSON erreur stable
  - **critique** ⇒ servi (best‑effort) tant que `max_inflight_total` n’est pas dépassé
- Hors mode dégradé :
  - **non‑critique** plafonné par `max_inflight_non_critical` (au‑delà ⇒ `503`)
  - **critique** plafonné uniquement par `max_inflight_total` (hard cap de protection process)

## 3) Configuration (TOML)

Dans `config/config.toml` et `config/raspberry.toml` :

```toml
[overload]
enabled = true
max_inflight_total = 512
max_inflight_non_critical = 32
degraded_retry_after_seconds = 1
hysteresis_ms = 1500
autosave_gc_queue_depth_degraded = 500
```

Guidelines :
- Raspberry : réduire `max_inflight_total` (ex. 256) et `max_inflight_non_critical` (ex. 16).
- Si autosave group‑commit est activé et que la file monte, baisser `autosave_gc_queue_depth_degraded` (ex. 200).

## 4) Observabilité (logs + métriques)

### Logs
- Transition entrée/sortie :
  - `overload: entering degraded mode` (avec `reason`)
  - `overload: leaving degraded mode`

### Métriques Prometheus
- `qcm_overload_degraded_state` (gauge 0/1)
- `qcm_overload_rejected_noncritical_total` (counter)

## 5) Exploitation pendant un EXAM (runbook)

- Ne pas lancer d’exports / regrade / analytics lourds durant un examen.
- Si le mode dégradé s’enclenche :
  1. Vérifier CPU/IO (surtout stockage SQLite).
  2. Vérifier contention DB (`qcm_db_tx_total{outcome="err"}` / `SQLITE_BUSY`).
  3. Diminuer `max_inflight_non_critical` si l’admin/correcteur génère du trafic.
  4. Priorité absolue : **seal**, puis **heartbeat/unlock/autosave**.

## 6) Contrat de réponse en cas de rejet

Non‑critique rejeté (exemple) :
- HTTP `503`
- Header `Retry-After: 1` (ou `2` selon config)
- Body JSON (format d’erreur normalisé existant) :
  - `error.code = "overloaded"`
  - `error.http = 503`
  - `error.retry_after_ms` présent
  - `error.details` contient `degraded`, `reason`, `class`, `path`
