# Preuve — Rapport test de charge (template)

- Date :
- Environnement (machine, OS, CPU/RAM/disque) :
- Version serveur (git sha / tag) :
- Config utilisée (chemin + diff éventuel) :
- Reverse-proxy (oui/non, config) :
- Outil : k6
- Scripts : `tools/load/k6/*`
- Paramètres : users, ramp, duration, host :

## Scénarios exécutés
- [ ] Burst start (préopen/ready/unlock)
- [ ] Steady (heartbeat + autosave)
- [ ] Soak (longue session)
- [ ] Fin d’exam (seal simultané)

## Résultats (chiffrés)
> Remplir p95/p99 par endpoint critique (référence `docs/slo.md`).

| Endpoint | p95 (ms) | p99 (ms) | 5xx rate | PASS/FAIL | Notes |
|---|---:|---:|---:|---|---|
| POST /exam/:id/ready |  |  |  |  |  |
| POST /exam/:id/unlock_window |  |  |  |  |  |
| POST /exam/:id/autosave |  |  |  |  |  |
| POST /exam/:id/heartbeat |  |  |  |  |  |
| POST /exam/:id/seal |  |  |  |  |  |

## Observations
- Overload activé ? (`qcm_overload_degraded_state`)
- Rejets non-critiques ? (`qcm_overload_rejected_noncritical_total`)
- Autosave queue depth max ? (`qcm_autosave_gc_queue_depth`)
- Rejets autosave GC ? (`qcm_autosave_gc_rejected_full_total`)

## Conclusion
- PASS/FAIL global (selon `docs/slo.md`) :
- Risques identifiés :
- Actions décidées (avec propriétaire + date) :

## Artefacts
- Logs (chemin) :
- Export métriques (snapshot) :
- Fichiers résultats k6 (json/csv) :
