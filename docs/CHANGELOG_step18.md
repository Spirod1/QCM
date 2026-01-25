# CHANGELOG — Step18 (Training SRS local-first)

## Résumé
- Ajout d’une couche **SRS (Spaced Repetition)** pour le mode **TRAINING (decks serveur)**, stockée **localement** dans IndexedDB.
- Nouvelle entrée UI **“Réviser maintenant”** avec 4 grades : **Again / Hard / Good / Easy**.
- Statistiques de progression (dues, vues, taux global, tags faibles best-effort).
- **EXAM inchangé** (anti-fuite, offline/lockdown, seal, HMAC/seq, etc.).

## Fichiers modifiés
- `public/static/idb_training.js`
  - DB_VERSION bump **v2**
  - nouveaux stores : `srs_cards`, `training_meta`, `training_events`
  - nouvelles APIs : `metaGet/metaSet`, `srsDeckStats`, `srsBuildQueue`, `srsApply`, `srsDeckProgress`, `srsResetDeck`
- `public/static/app.js`
  - TRAINING (decks serveur) : bouton **Réviser maintenant (SRS)** + application de l’algorithme via IndexedDB
- `docs/training-srs.md` (nouveau)

## Notes
- Aucun framework / lib ajouté.
- Aucun endpoint serveur ajouté/modifié.
