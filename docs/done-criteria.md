# Done criteria & STOP RULE (CDC-grade)

Ce document définit :
- **quand le projet est “done”** (livrable prêt à opérer),
- la **STOP RULE** : quand arrêter d’optimiser et geler.

---

## Définition “Done” (minimum CDC-grade)

Le système est considéré prêt lorsque :

### 1) SLO & budgets validés par preuves
- Les SLO chiffrés de `docs/slo.md` sont **PASS** via rapports de charge remplis :
  - `docs/proofs/load-test-report-template.md`
- Le taux 5xx respecte le budget (bloquant).

### 2) Continuité EXAM (invariants)
- EXAM : scoring 100% serveur, aucune bonne réponse déductible côté client.
- Pack chiffré + unlock progressif (fenêtre N).
- Autosave : ACK sans perte, idempotency (request-id) en charge.
- Perte de liveness : purge + écran bloquant, reprise validée serveur.
- Temps officiel serveur.

### 3) Ops : sauvegarde/restauration prouvées
- Politique backup en place : `docs/ops/backup-policy.md`
- Restore drill **PASS** : `docs/proofs/restore-drill-report-template.md`

### 4) Sécurité : checklists PASS
- `docs/security-validation-plan.md` complété
- Rapport sécurité **PASS** : `docs/proofs/security-validation-report-template.md`

### 5) Preuves emballées (bundle)
- Les preuves (rapports remplis + sorties scripts + configs + snapshot environnement) sont **emballées** via :
  - `bash scripts/collect_proofs.sh`
- Un bundle final est archivé : `artifacts/proofs_bundle_YYYYMMDD_HHMM.zip` avec `MANIFEST.json` (sha256).

### 6) Observabilité minimale
- `/metrics` expose au moins :
  - overload state + rejects
  - autosave queue depth + rejects
  - métriques HTTP (5xx + latence hist)

---

## STOP RULE (point final)

### Principe
Une fois les SLO atteints et les preuves produites :
- **on fige** (freeze) et on arrête d’ajouter de la complexité.
- toute itération doit être décidée **sur métriques réelles**, pas sur intuition.

### Changements interdits pendant examen
- Déploiement / changement binaire
- Migration DB
- Changement config nécessitant restart
- Redémarrage process/machine
- Activation debug/logging verbeux qui perturbe les performances

### Changements autorisés pendant examen (très limités)
- Observation (lecture métriques/logs)
- Actions non intrusives côté reverse‑proxy déjà en place (ex. limiter non‑critique)
- Communication surveillants (procédures)

### Décider d’une nouvelle itération
Uniquement si :
1) une alerte critique s’est déclenchée (voir `docs/ops/alerting-thresholds.md`), **et**
2) un rapport d’incident/post‑mortem existe (`docs/ops/incident-response.md`), **et**
3) un plan de validation est défini (charge + sécurité + restore drill).

---

## Références opérationnelles
- Runbook “jour J” : `docs/ops/exam-day-runbook.md`
- Alerting : `docs/ops/alerting-thresholds.md`
- Freeze/rollback : `docs/ops/exam-freeze-and-rollback.md`
