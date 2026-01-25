# Exercices de restauration (restore-drills)

## Objectif
Prouver régulièrement que la restauration fonctionne (CDC : durabilité + auditabilité).

## Fréquence
- **Mensuel** minimum (hors période d’examen).
- **Avant** chaque fenêtre d’examen importante (si changement infra/config).

## Procédure (drill)
1) Sélectionner un backup primaire + secondaire (mêmes timestamps).
2) Restaurer dans un environnement isolé (staging “restore-lab”).
3) Vérifier :
   - intégrité hash (SHA-256),
   - démarrage serveur,
   - lecture tentatives + audit,
   - impossibilité de muter une tentative scellée (423),
   - cohérence “no loss” sur autosaves (échantillon).
4) Produire un rapport (date, opérateur, backup id, résultat PASS/FAIL).
5) Archiver la preuve sous `artifacts/restore-drills/YYYY-MM-DD/`.

## Critères PASS/FAIL
- PASS : restauration complète + vérifications OK.
- FAIL : corruption, données manquantes, impossibilité de démarrer, audit incohérent.
