# Incident response (mode dégradé) — incident-response

## Objectif
Maintenir la capacité de **seal/unlock/autosave** en priorité (CDC), même sous incident.

## Déclencheurs
- Latences p99 hors SLO durablement
- Taux 5xx > budget
- Saturation CPU/RAM
- Perte partielle de DB/IO (timeouts)

## Priorités
1) **Scellage** (`/seal`) et durabilité (ACK)
2) **Autosave** (`/autosave`) — éviter perte de réponses
3) **Unlock** (`/unlock_window`) — continuité d’examen
4) **Heartbeat** — liveness (sinon lockdown)
5) Dashboards, exports, analytics (déprioriser)

## Actions rapides (runbook)
- Activer rate limiting plus strict sur endpoints non critiques (admin exports).
- Dégrader UI admin/grader (désactiver pages lourdes, exports volumineux).
- Surveiller métriques `/metrics` : latences, 5xx, locks, queue autosave.
- Déclencher snapshots plus fréquents si IO OK, sinon stabiliser d’abord.

## Communication
- Informer surveillants : statut, impact, consignes.
- Journaliser toutes décisions (horodatage serveur, opérateur).

## Post-mortem
- Rapport : timeline, cause, correctifs, actions préventives.
- Archiver `request_id` et logs pertinents.
