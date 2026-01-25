# Freeze & rollback (exam-freeze-and-rollback)

**Invariants CDC :**
- Pas de redémarrage pendant examen.
- Une seule tentative active / compte.
- Scellage ACK = perte 0.

## “Freeze” (pendant examen)
- Interdiction de déployer, redémarrer, migrer DB, changer config.
- Seules actions autorisées :
  - ajuster rate limit proxy (si DoS),
  - augmenter ressources (scale vertical) si possible sans restart,
  - activer mode dégradé (voir `incident-response.md`).

## Rollback (hors fenêtre examen uniquement)
1) Fermer l’accès (maintenance) — pas d’élèves connectés.
2) Sauvegarder l’état courant (backup primaire + secondaire).
3) Déployer version N-1.
4) Restaurer DB si nécessaire (sinon migration backward-compatible).
5) Vérifier smoke tests : login, ready, unlock, autosave, seal.
6) Rouvrir.

## Gating release
- Toute release avant examen doit passer :
  - charge (burst/steady/soak/seal),
  - plan sécurité (checklists + rapport),
  - drill restauration récent.
