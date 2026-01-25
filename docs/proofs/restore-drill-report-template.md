# Preuve — Rapport restore drill (template)

- Date :
- Environnement restauration (machine, OS, disque) :
- Version serveur :
- Config utilisée :
- Référence procédure : `docs/ops/restore-drills.md`

## Backup utilisé
- Type (local/offsite) :
- Identifiant / chemin :
- Hash (sha256) :
- Chiffrement (oui/non, méthode) :
- Rétention / politique : `docs/ops/backup-policy.md`

## Procédure
1) Arrêt contrôlé (hors examen)
2) Restauration DB + artefacts
3) Vérifications intégrité
4) Démarrage et probes

## Vérifications
- [ ] /healthz OK
- [ ] /readyz OK (DB accessible)
- [ ] /metrics OK
- [ ] Requête “lecture” de contrôle (ex. list attempts/admin) OK
- [ ] Vérification WAL / cohérence (selon procédure)

## Mesures
- Temps total restauration (min) :
- Temps indisponibilité (min) :
- Observations I/O :

## Résultat
- PASS/FAIL :
- Problèmes rencontrés :
- Actions correctives (owner/date) :

## Artefacts
- Logs (chemin) :
- Commandes utilisées :
- Snapshots / checksums :
