# Plan de validation sécurité (Step28)

**Source de vérité :** `CDC.md` (invariants EXAM, anti-triche, scoring 100% serveur).  
Objectif : fournir une checklist adversariale et un format de rapport, à archiver pour audit.

## Portée
- Mode **EXAM** : pack chiffré, unlock progressif, heartbeat, autosave, seal signé, anti-offline purge.
- Mode **TRAINING** : local-first (IndexedDB), feedback immédiat (hors périmètre “zéro leak EXAM”).
- Front : vanilla JS + Web APIs natives. Serveur : Rust (axum/tokio/tower).  
  Toute logique critique (scoring, droits, intégrité, crypto) reste côté serveur.

## Pré-requis
- Environnement de staging identique à prod (TLS, cookies, CSP, rate limit).
- Comptes de test : student, admin, grader.
- Accès logs/audit + métriques (`/metrics`) selon votre déploiement.

## Checklist applicative (Web)
Voir `tools/security/checklists/web-app.md`.

## Checklist protocole EXAM (anti-triche / intégrité)
Voir `tools/security/checklists/exam-protocol.md`.

## Format de rapport (obligatoire)
Utiliser le template : `tools/security/report_templates/security_report.md`.

## Archivage / preuve
- Archiver sous `artifacts/security/YYYY-MM-DD_<scope>/` :
  - rapport rempli (md/pdf),
  - commandes/outils utilisés (Burp export, scripts),
  - extraits de logs avec `request_id`/`trace_id`,
  - captures (si applicable).

## Critères PASS/FAIL
**PASS** si :
- Aucun contournement des invariants EXAM (pas d’accès aux bonnes réponses côté client, scoring 100% serveur).
- Pas de faille critique : auth/session fixation, CSRF, XSS, injection, IDOR, replay/tamper protocole.
- Contrôles “lockdown on offline” vérifiables (purge DOM/buffers/CacheStorage + écran bloquant + reprise serveur).

**FAIL** si une seule faille critique est reproductible.
