# Rapport validation sécurité — <SCOPE> — YYYY-MM-DD

## Contexte
- Environnement : dev / staging / prod
- Version : (git sha / tag)
- Configuration : (fichier config + overrides)
- Dataset : (exam_version_id / nb questions / taille pack)
- Outils : (Burp, ZAP, scripts, etc.)

## Résumé exécutif
- Statut : PASS / FAIL
- Risques critiques : (oui/non)
- Correctifs proposés : (liste)

## Tests effectués

### 1) Web app (XSS/CSP/CSRF/Session/Injection)
Checklist : `tools/security/checklists/web-app.md`  
Résultats :
- [ ] XSS …
- [ ] CSP …
- [ ] CSRF …
- [ ] Sessions …
- [ ] Injection …
- [ ] DoS …

### 2) Protocole EXAM
Checklist : `tools/security/checklists/exam-protocol.md`  
Résultats :
- [ ] No-good-answers …
- [ ] Pack …
- [ ] Unlock …
- [ ] Heartbeat …
- [ ] Autosave …
- [ ] Seal …

## Findings (détails)
Pour chaque finding :
- **ID** : SEC-###
- **Sévérité** : Critique / Haute / Moyenne / Basse
- **Description**
- **Impact**
- **Étapes de repro**
- **Preuves** (captures, logs `request_id`, payloads)
- **Correctif recommandé**
- **Statut** : Ouvert / Corrigé / Accepté

## Annexes
- Logs / exports / captures
- Paramètres exacts (headers, request ids)
