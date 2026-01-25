# Preuve — Rapport validation sécurité (template)

- Date :
- Version serveur :
- Config (csp/headers/session) :
- Environnement (staging/prod) :
- Références :
  - `docs/security-validation-plan.md`
  - `tools/security/checklists/*`

## Périmètre
- Routes EXAM (ready/unlock/autosave/heartbeat/seal)
- Auth/session
- Admin/non-critique
- SW/CacheStorage (côté client) — purge offline

## Résultats checklists
### Web App
- [ ] XSS (CSP effective)
- [ ] CSRF
- [ ] Injection (SQL/JSON/path)
- [ ] Session fixation / cookies
- [ ] Brute-force / rate limit
- [ ] Headers sécurité (HSTS, etc.)
- [ ] TLS

### Protocole EXAM
- [ ] Anti-rejeu / idempotency (`X-Request-Id`)
- [ ] Seq/ack (désynchro / tamper)
- [ ] Replay unlock / payload tamper
- [ ] Extraction cache (pack chiffré)
- [ ] Offline purge vérifiable
- [ ] Seal signé / immutabilité serveur

## Findings (table)
| ID | Sévérité | Description | Repro | Route | Statut | Fix |
|---|---|---|---|---|---|---|
|  |  |  |  |  |  |  |

## Conclusion
- PASS/FAIL :
- Exceptions (si any) :
- Actions décidées (owner/date) :

## Artefacts
- Captures / logs (request_id) :
- Fichiers de config :
- Notes de reproduction :
